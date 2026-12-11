use super::arguments::{arg, operand, required};
use crate::{
    Error, Request, Result,
    config::{self, Auth, Config},
    storage::Store,
};
use serde_json::{Value, json};

pub(super) async fn selected(store: &Store, r: &Request) -> Result<Option<config::LoadedFile>> {
    if arg(r, "state").unwrap_or("file") == "loaded" {
        if let Some(snapshot) = crate::service::loaded(store).await? {
            return Ok(Some(snapshot));
        }
        return Ok(None);
    }
    Ok(Some(config::load(store)?))
}
/// A reference of the form `tmax/<route>` names the derived gateway provider's
/// child, which only mirrors a public route; describing it as a concrete model
/// would invent metadata the gateway does not own.
fn reject_gateway_reference(config: &Config, reference: &str) -> Result<()> {
    if let Ok((provider, _)) = config::qualified(reference)
        && config.is_gateway_provider(provider)
    {
        return Err(Error::new(
            "invalid_reference",
            "The gateway provider exposes the gateway's routes; inspect the public route name instead",
        )
        .field(reference));
    }
    Ok(())
}
pub(super) fn model_list(config: &Config, r: &Request) -> Result<Value> {
    let mut entries = Vec::new();
    if arg(r, "kind") != Some("alias") {
        for (id, p) in &config.providers {
            if config.is_gateway_provider(id) {
                continue;
            }
            if arg(r, "provider").is_some_and(|v| v != id) {
                continue;
            }
            for (mid, m) in &p.models {
                let protocols = crate::provider_integration::protocols(p)?;
                if arg(r, "protocol").is_some_and(|proto| !protocols.iter().any(|p| p == proto)) {
                    continue;
                }
                entries.push(json!({"id":format!("{id}/{mid}"),"kind":"concrete","enabled":p.enabled&&m.enabled,"published_protocols":if p.enabled&&m.enabled{protocols}else{Vec::new()},"availability":if p.auth.is_none(){"authentication_missing"}else{"unverified"}}));
            }
        }
    }
    if arg(r, "kind") != Some("concrete") && arg(r, "provider").is_none() {
        for a in &config.model_aliases {
            if arg(r, "protocol").is_some_and(|p| !a.publishes(p)) {
                continue;
            }
            entries.push(json!({"id":a.id,"protocols":a.protocols,"kind":"alias","enabled":a.enabled,"published_protocols":if a.enabled{a.protocols.clone()}else{Vec::new()},"continuity":a.continuity.as_deref().unwrap_or("session")}));
        }
    }
    Ok(json!({"models":entries}))
}
pub(crate) async fn explain(store: &Store, c: &Config, r: &Request) -> Result<Value> {
    let loaded = if arg(r, "state") == Some("loaded") {
        Some(
            crate::service::loaded_snapshot(store)
                .await?
                .ok_or_else(|| {
                    Error::new(
                        "runtime_unavailable",
                        "There is no loaded configuration to explain",
                    )
                })?,
        )
    } else {
        None
    };
    // The target, candidates and accepted metadata must belong to the same view.
    let c = loaded
        .as_ref()
        .map(|snapshot| &snapshot.file.config)
        .unwrap_or(c);
    let config = c;
    let requested = operand(r, 0)?.to_owned();
    // A public route name is never written as `tmax/<route>`; that spelling only
    // exists internally as a model reference and carries no owned metadata.
    reject_gateway_reference(config, &requested)?;
    let mut id = requested;
    let protocol = required(r, "protocol")?;
    let target = arg(r, "target");
    let agent = arg(r, "agent");
    let path = arg(r, "path");
    if target.is_some() && (agent.is_some() || path.is_some())
        || agent.is_some() != path.is_some()
        || arg(r, "agent-provider").is_some() && target.is_none()
    {
        return Err(Error::new(
            "invalid_arguments",
            "Select a declared target with an optional provider entry, or an agent and native path",
        ));
    }
    let context = if let Some(target) = target {
        let t = c
            .agents
            .get(target)
            .ok_or_else(|| Error::new("unknown_resource", "Target is not configured"))?;
        if let Some(name) = arg(r, "agent-provider") {
            let e = t.providers.get(name).ok_or_else(|| {
                Error::new("unknown_resource", "Native provider entry not configured")
            })?;
            if !c.is_gateway_provider(&e.provider) {
                id = format!("{}/{id}", e.provider);
            }
            json!({"kind":"agent_provider","target":target,"agent_provider":name,"agent":t.agent,"path":t.scope})
        } else {
            json!({"kind":"agent_target","target":target,"agent_provider":null,"agent":t.agent,"path":t.scope})
        }
    } else if let (Some(agent), Some(path)) = (agent, path) {
        crate::agent_integration::discover(store, Some(agent), Some(path)).await?;
        json!({"kind":"native_scope","target":null,"agent_provider":null,"agent":agent,"path":path})
    } else {
        json!({"kind":"gateway","target":null,"agent_provider":null,"agent":null,"path":null})
    };
    let entry = context["target"]
        .as_str()
        .zip(context["agent_provider"].as_str())
        .and_then(|(target, name)| c.agents.get(target)?.providers.get(name));
    if arg(r, "session").is_some() {
        if entry.is_some_and(|entry| !entry.is_relayed(config)) {
            return Err(Error::new(
                "invalid_arguments",
                "A retained gateway session cannot be inspected through an upstream-source entry",
            ));
        }
        let mut data = crate::service::control(store, config, r).await?;
        data["context"] = context;
        data["requested"] = json!({"id":r.operands.first(),"protocol":protocol});
        data["native_assessment"] =
            json!({"state":"not_reassessed","reason":"retained_destination_inspection"});
        return Ok(data);
    }
    let requirements =
        context["agent"]
            .as_str()
            .map(|agent| crate::agent_integration::compatibility::Context {
                agent,
                target: context["target"].as_str(),
                provider: entry.map(|e| e.provider.as_str()),
                gateway: entry.is_some_and(|e| e.is_relayed(config)),
            });
    let advice = crate::routing::Advice {
        native: requirements,
    };
    let mut data = if let Some(snapshot) = &loaded {
        crate::routing::explain_loaded_effective(
            store,
            config,
            &id,
            protocol,
            arg(r, "at"),
            snapshot.metadata.as_ref(),
            Some(&advice),
            Some(snapshot.quota_suspensions.as_ref()),
        )?
    } else {
        crate::routing::explain_native(store, config, &id, protocol, arg(r, "at"), Some(&advice))?
    };
    if requirements.is_some() {
        data["native_assessment"] = json!({"state":"assessed","scope":"protocol_provider_client_and_credential_handoff","native_login_readiness":"safe_operation_metadata_checked_for_direct_login","secret_reads":false,"native_apply":"not_requested"});
    }
    data["context"] = context;
    data["requested"] = json!({"id":r.operands.first(),"protocol":protocol});
    Ok(data)
}
pub(crate) fn network_view(c: &Config, revision: &str, exists: bool, state: &str) -> Value {
    let n = c.network.as_ref();
    let mode = if n.is_some() { "proxy" } else { "direct" };
    let u = n.and_then(|n| url::Url::parse(&n.proxy_url).ok());
    json!({"state":state,"snapshot_state":if exists{"available"}else{"absent"},"policy":{"snapshot_state":if exists{"available"}else{"absent"},"configuration_revision":revision,"configured":n,"effective":{"mode":mode,"proxy_url":u.as_ref().map(url::Url::as_str),"proxy_scheme":u.as_ref().map(url::Url::scheme),"proxy_host":u.as_ref().and_then(url::Url::host_str),"proxy_port":u.as_ref().and_then(|u|u.port().or_else(||match u.scheme(){"http"=>Some(80),"https"=>Some(443),"socks5"=>Some(1080),_=>None}))},"reason_code":if n.is_none(){json!("default_direct")}else{Value::Null}},"future_work_scope":if state=="loaded"{"daemon"}else{"independent_cli"}})
}

fn quota_projection(store: &Store, config: &Config, id: &str, loaded: bool) -> Value {
    crate::observations::quota_status(store, config, id, loaded)
        .unwrap_or_else(|error| json!({"state":"unavailable","reason_code":error.code}))
}

pub(super) fn loaded_quota_projection(
    loaded: &Result<Option<crate::service::LoadedSnapshot>>,
    id: &str,
) -> Value {
    match loaded {
        Ok(Some(snapshot)) if !snapshot.file.config.providers.contains_key(id) => {
            json!({"state":"unavailable","reason_code":"provider_missing"})
        }
        Ok(Some(snapshot)) => snapshot
            .quota_suspensions
            .as_ref()
            .and_then(|statuses| statuses.get(id))
            .filter(|status| {
                status.is_object() && status.get("state").and_then(Value::as_str).is_some()
            })
            .cloned()
            .unwrap_or_else(
                || json!({"state":"unavailable","reason_code":"quota_state_unavailable"}),
            ),
        Ok(None) => json!({"state":"unavailable","reason_code":"no_loaded_snapshot"}),
        Err(error) => json!({"state":"unavailable","reason_code":error.code}),
    }
}

pub(super) async fn provider_list(
    store: &Store,
    file: &config::LoadedFile,
    r: &Request,
) -> Result<Value> {
    let config = &file.config;
    let saved = config::load(store);
    let loaded = crate::service::loaded_snapshot(store).await;
    let providers = config.providers.iter().map(|(id,p)| {
            let observations = crate::observations::summary(store, config, id)
                .unwrap_or_else(|error| json!({"state":"unavailable","reason_code":error.code}));
            let file_quota = match &saved {
                Ok(saved) if saved.config.providers.contains_key(id) => quota_projection(store, &saved.config, id, false),
                Ok(_) => json!({"state":"unavailable","reason_code":"provider_missing"}),
                Err(error) => json!({"state":"unavailable","reason_code":error.code}),
            };
            let loaded_quota = loaded_quota_projection(&loaded, id);
            let mut quota = if arg(r, "state") == Some("loaded") { loaded_quota.clone() } else { file_quota.clone() };
            quota["views"] = json!({"file":file_quota,"loaded":loaded_quota});
            json!({"id":id,"source":if config.is_gateway_provider(id){"gateway"}else{"upstream"},"name":p.overrides.name,"enabled":p.enabled,"authentication":match p.auth{Some(Auth::ApiKey{..})=>"api-key",Some(Auth::Login{..})=>"login",None=>"not_configured"},"subscription":p.subscription.as_ref().and_then(|s|s.plan.as_ref()),"observations":observations,"quota_suspension":quota,"affected_targets":config.agents.values().filter(|t|t.providers.values().any(|e|e.provider.as_str()==id)).count()})
        }).collect::<Vec<_>>();
    Ok(json!({"providers":providers,"revision":file.revision}))
}

pub(super) async fn provider_inspect(
    store: &Store,
    file: &config::LoadedFile,
    r: &Request,
) -> Result<Value> {
    let config = &file.config;
    let id = operand(r, 0)?;
    let p = config
        .providers
        .get(id)
        .ok_or_else(|| Error::new("unknown_resource", "Provider is not configured"))?;
    let loaded = crate::service::loaded_snapshot(store).await;
    let endpoint = |c: &Config, revision: &str| -> Value {
        match c.providers.get(id) {
            Some(p) => {
                json!({"snapshot_state":"available","configuration_revision":revision,"configured":{"endpoints":p.endpoints},"resolution":crate::provider_integration::endpoint_view(p).ok(),"reason_code":null})
            }
            None => {
                json!({"snapshot_state":"available","configuration_revision":revision,"configured":null,"resolution":null,"reason_code":"provider_missing"})
            }
        }
    };
    let loaded_endpoint = match &loaded {
        Ok(Some(loaded)) => endpoint(&loaded.file.config, &loaded.file.revision),
        Ok(None) => {
            json!({"snapshot_state":"absent","configuration_revision":null,"configured":null,"resolution":null,"reason_code":"no_loaded_snapshot"})
        }
        Err(error) => {
            json!({"snapshot_state":"unavailable","configuration_revision":null,"configured":null,"resolution":null,"reason_code":error.code})
        }
    };
    let quota_guard = |c: &Config, revision: &str| -> Value {
        match c.providers.get(id) {
            Some(p) => {
                json!({"snapshot_state":"available","configuration_revision":revision,"policy":p.quota_guard,"reason_code":null})
            }
            None => {
                json!({"snapshot_state":"available","configuration_revision":revision,"policy":null,"reason_code":"provider_missing"})
            }
        }
    };
    let loaded_quota_guard = match &loaded {
        Ok(Some(loaded)) => quota_guard(&loaded.file.config, &loaded.file.revision),
        Ok(None) => {
            json!({"snapshot_state":"absent","configuration_revision":null,"policy":null,"reason_code":"no_loaded_snapshot"})
        }
        Err(error) => {
            json!({"snapshot_state":"unavailable","configuration_revision":null,"policy":null,"reason_code":error.code})
        }
    };
    let observations = crate::observations::inspect(store, config, id)
        .unwrap_or_else(|error| json!({"state":"unavailable","reason_code":error.code}));
    let now = chrono::Utc::now();
    let unavailable = |error: Error| json!({"state":"unavailable","reason_code":error.code});
    let file_failure = config::load(store)
        .and_then(|file| crate::failures::inspect(store, &file.config, id, now))
        .unwrap_or_else(unavailable);
    let loaded_failure = match &loaded {
        Ok(Some(file)) => crate::failures::inspect_loaded(store, &file.file.config, id, now)
            .unwrap_or_else(unavailable),
        Ok(None) => json!({"state":"unavailable","reason_code":"no_loaded_snapshot"}),
        Err(error) => unavailable(error.clone()),
    };
    let mut failure_state = if arg(r, "state") == Some("loaded") {
        loaded_failure.clone()
    } else {
        file_failure.clone()
    };
    failure_state["views"] = json!({"file":file_failure,"loaded":loaded_failure});
    let file_quota = config::load(store)
        .map(|file| quota_projection(store, &file.config, id, false))
        .unwrap_or_else(unavailable);
    let loaded_quota = loaded_quota_projection(&loaded, id);
    let mut quota_suspension = if arg(r, "state") == Some("loaded") {
        loaded_quota.clone()
    } else {
        file_quota.clone()
    };
    quota_suspension["views"] = json!({"file":file_quota,"loaded":loaded_quota});
    let mut data = json!({"id":id,"source":if config.is_gateway_provider(id){"gateway"}else{"upstream"},"provider":p,"metadata":crate::catalog::effective(store,p,None)?,"endpoints":{"file":endpoint(config,&file.revision),"loaded":loaded_endpoint},"quota_guard":{"file":quota_guard(config,&file.revision),"loaded":loaded_quota_guard},"quota_suspension":quota_suspension,"identity":null,"upstream_authentication":"unverified","observations":observations,"failure_state":failure_state,"renewal":p.subscription.as_ref().and_then(|s|s.renewal_date),"via":match &p.auth{Some(Auth::Login{via,..})=>Some(via),_=>None}});
    data["usage_source"] = match &loaded {
        Ok(Some(loaded)) => usage_source_view(store, &loaded.file.config, id, "loaded"),
        _ => usage_source_view(store, config, id, "file"),
    };
    if config.is_gateway_provider(id) {
        data["delivery"] = crate::agent_integration::delivery(store, config).await?;
    }
    Ok(data)
}

fn usage_source_view(store: &Store, config: &Config, id: &str, view: &str) -> Value {
    let Some(provider) = config.providers.get(id) else {
        return json!({"view":view,"state":"absent","plugin":null,"version":null,"source":null,"reason_code":"provider_missing","last_reading":null});
    };
    let Some(declaration) = &provider.usage_source else {
        return json!({"view":view,"state":"absent","plugin":null,"version":null,"source":null,"reason_code":null,"last_reading":crate::usage::source::latest_reading(store,id)});
    };
    let last_reading = crate::usage::source::latest_reading(store, id);
    let path = match crate::usage::source::Source::checked_path(store, &declaration.plugin) {
        Ok(path) => path,
        Err(error) => {
            return json!({"view":view,"state":"unavailable","plugin":declaration.plugin,"version":declaration.version,"source":null,"reason_code":error.code,"last_reading":last_reading});
        }
    };
    if !path.exists() {
        return json!({"view":view,"state":"unavailable","plugin":declaration.plugin,"version":declaration.version,"source":null,"reason_code":"plugin_missing","last_reading":last_reading});
    }
    match crate::usage::source::Source::from_path(&path) {
        Ok(source) if source.id != declaration.plugin => json!({
            "view":view,"state":"unavailable","plugin":declaration.plugin,"version":declaration.version,
            "source":null,"reason_code":"plugin_id_mismatch","last_reading":last_reading
        }),
        Ok(source) if source.version != declaration.version => json!({
            "view":view,"state":"unavailable","plugin":declaration.plugin,"version":declaration.version,
            "source":source.identity(),"reason_code":"plugin_version_mismatch","last_reading":last_reading
        }),
        Ok(source) => json!({
            "view":view,"state":"configured","plugin":source.id,"version":source.version,
            "source":source.identity(),"reason_code":null,
            "window":source.window,"basis":source.basis.as_str(),"unit":source.unit,
            "last_reading":last_reading
        }),
        Err(error) => json!({
            "view":view,"state":"unavailable","plugin":declaration.plugin,"version":declaration.version,
            "source":null,"reason_code":error.code,"last_reading":last_reading
        }),
    }
}

pub(super) fn model_inspect(
    store: &Store,
    file: &config::LoadedFile,
    r: &Request,
) -> Result<Value> {
    let config = &file.config;
    let id = operand(r, 0)?;
    reject_gateway_reference(config, id)?;
    if let Ok((p, m)) = config::model(config, id) {
        let metadata = crate::catalog::effective(store, p, Some((config::qualified(id)?.1, m)))?;
        let protocols = crate::provider_integration::protocols(p)?;
        let native_projection =
            crate::agent_integration::reasoning_projection(&metadata["effective"], &protocols);
        let gateway_projection: serde_json::Map<String, Value> = protocols
            .iter()
            .map(|protocol| {
                let input_metadata =
                    crate::reasoning::input_metadata(&metadata["effective"], m, protocol);
                let projection = crate::agent_integration::reasoning_projection(
                    &input_metadata,
                    std::slice::from_ref(protocol),
                );
                (protocol.clone(), projection)
            })
            .collect();
        return Ok(
            json!({"kind":"concrete","qualified_model":id,"configuration":m,"metadata":metadata,"native_projection":native_projection,"gateway_projection":gateway_projection,"protocols":protocols,"revision":file.revision,"priority_evaluation":crate::routing::explain(store,config,id,arg(r,"protocol").unwrap_or("chat-completions"),None)?}),
        );
    }
    let alias = config
        .model_aliases
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| Error::new("unknown_resource", "Alias is not configured"))?;
    let protocol = match arg(r, "protocol") {
        Some(requested) if alias.publishes(requested) => requested,
        Some(requested) => {
            return Err(Error::new(
                "invalid_arguments",
                "The alias does not declare that protocol",
            )
            .field(requested));
        }
        None => &alias.protocols[0],
    };
    let snapshot = crate::catalog::read(store, "accepted")?;
    let effective = crate::reasoning::alias_metadata(config, snapshot.as_ref(), alias, protocol)?;
    let input_capability =
        crate::reasoning::alias_input_capability(config, snapshot.as_ref(), alias)?;
    let native_projection = crate::agent_integration::reasoning_projection(
        &effective,
        std::slice::from_ref(&protocol.to_string()),
    );
    Ok(
        json!({"kind":"alias","definition":alias,"protocol":protocol,"continuity":alias.continuity.as_deref().unwrap_or("session"),"revision":file.revision,"capabilities":{"input":input_capability},"metadata":{"effective":effective,"source":snapshot.as_ref().map(|s| &s.source),"metadata_revision":snapshot.as_ref().map(|s| &s.revision)},"native_projection":native_projection}),
    )
}

pub(super) fn model_rules(
    store: &Store,
    config: &Config,
    r: &Request,
    path: &str,
) -> Result<Value> {
    let id = operand(r, 0)?;
    let (_, m) = config::model(config, id)?;
    let evaluation = crate::routing::explain(
        store,
        config,
        id,
        arg(r, "protocol").unwrap_or("chat-completions"),
        arg(r, "at"),
    )?;
    if path.ends_with("inspect") {
        let rule = m
            .priority_rules
            .iter()
            .find(|rule| rule.id == r.operands[1])
            .ok_or_else(|| Error::new("unknown_resource", "Priority rule is not configured"))?;
        return Ok(
            json!({"qualified_model":id,"state":arg(r,"state").unwrap_or("file"),"rule":rule,"priority_evaluation":evaluation}),
        );
    }
    Ok(json!({"qualified_model":id,"rules":m.priority_rules,"priority_evaluation":evaluation}))
}

pub(super) fn agent_list(config: &Config) -> Result<Value> {
    Ok(
        json!({"agents":config.agents.iter().map(|(id,t)|json!({"target":id,"agent":t.agent,"path":t.scope,"provider_count":t.providers.len(),"model_count":t.providers.values().map(|e|e.models.len()).sum::<usize>(),"default_configured":t.default.is_some()})).collect::<Vec<_>>()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loaded_quota_uses_daemon_projection_and_fails_closed_when_missing() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        store
            .write_raw(
                "tmax.toml",
                b"version=2\n[providers.p]\nintegration='opencode-go'\n",
            )
            .unwrap();
        let file = config::load(&store).unwrap();
        let pending =
            json!({"state":"suspended","persistence":"pending","durability":"unconfirmed"});
        let mut loaded = Ok(Some(crate::service::LoadedSnapshot {
            file,
            metadata: None,
            quota_suspensions: Some(serde_json::Map::from_iter([("p".into(), pending.clone())])),
        }));
        assert_eq!(loaded_quota_projection(&loaded, "p"), pending);
        assert_eq!(
            loaded_quota_projection(&loaded, "other")["reason_code"],
            "provider_missing"
        );
        loaded.as_mut().unwrap().as_mut().unwrap().quota_suspensions = None;
        assert_eq!(
            loaded_quota_projection(&loaded, "p")["reason_code"],
            "quota_state_unavailable"
        );
        assert_eq!(
            loaded_quota_projection(&Ok(None), "p")["reason_code"],
            "no_loaded_snapshot"
        );
        assert_eq!(
            loaded_quota_projection(&Err(Error::new("daemon_unavailable", "unavailable")), "p")["state"],
            "unavailable"
        );
    }

    #[tokio::test]
    async fn provider_inspection_exposes_quota_guard_policy() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let text = "version=2\n[providers.p]\nintegration='deepseek'\n[providers.p.quota_guard]\n";
        store.write_raw("tmax.toml", text.as_bytes()).unwrap();
        let file = config::load(&store).unwrap();
        let request = Request {
            command: vec!["provider".into(), "inspect".into()],
            operands: vec!["p".into()],
            arguments: Default::default(),
            dry_run: false,
            if_revision: None,
        };
        let inspect = provider_inspect(&store, &file, &request).await.unwrap();
        assert_eq!(
            inspect["provider"]["quota_guard"]["max_observation_age_seconds"],
            3600
        );
        assert_eq!(
            inspect["quota_guard"]["file"]["policy"]["max_observation_age_seconds"],
            3600
        );
        assert_eq!(inspect["quota_guard"]["loaded"]["snapshot_state"], "absent");
    }

    #[tokio::test]
    async fn provider_inspection_reports_a_configured_usage_source() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let text = "version=2\n[providers.p]\nintegration='custom'\n[providers.p.endpoints]\nchat-completions='http://127.0.0.1:39999'\n[providers.p.usage_source]\nplugin='openkodo-credits'\nversion='1.0.0'\n";
        store.write_raw("tmax.toml", text.as_bytes()).unwrap();
        std::fs::create_dir_all(store.root.join("usage-sources")).unwrap();
        std::fs::write(
            store.root.join("usage-sources/openkodo-credits.toml"),
            "schema='tmax.usage-source/1'\nid='openkodo-credits'\nversion='1.0.0'\nwindow='credits'\nbasis='credit'\nunit='micro-credit'\n[extract]\nremaining={from='header',name='x-remaining',type='exact_decimal'}\n",
        )
        .unwrap();
        let file = config::load(&store).unwrap();
        let request = Request {
            command: vec!["provider".into(), "inspect".into()],
            operands: vec!["p".into()],
            arguments: Default::default(),
            dry_run: false,
            if_revision: None,
        };
        let inspect = provider_inspect(&store, &file, &request).await.unwrap();
        assert_eq!(inspect["usage_source"]["state"], "configured");
        assert_eq!(inspect["usage_source"]["view"], "file");
        assert_eq!(
            inspect["usage_source"]["source"],
            "plugin:openkodo-credits@1.0.0"
        );
        assert!(inspect["usage_source"]["last_reading"].is_null());
    }

    #[tokio::test]
    async fn provider_inspection_reports_fixed_regional_destination_without_region_field() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let text = "version=2\n[providers.p]\nintegration='minimax-cn-coding-plan'\n";
        store.write_raw("tmax.toml", text.as_bytes()).unwrap();
        let file = config::load(&store).unwrap();
        let request = Request {
            command: vec!["provider".into(), "inspect".into()],
            operands: vec!["p".into()],
            arguments: Default::default(),
            dry_run: false,
            if_revision: None,
        };
        let inspect = provider_inspect(&store, &file, &request).await.unwrap();
        let endpoint = &inspect["endpoints"]["file"];
        assert!(endpoint["configured"].get("region").is_none());
        assert_eq!(endpoint["configured"]["endpoints"], json!({}));
        assert_eq!(endpoint["resolution"]["source"], "integration");
        assert_eq!(
            endpoint["resolution"]["endpoints"]["messages"],
            "https://api.minimaxi.com/anthropic"
        );
    }

    #[cfg(unix)]
    #[test]
    fn model_inspect_separates_gateway_maps_from_upstream_native_capabilities() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let text = "version=2\n[providers.p]\nintegration='custom'\n[providers.p.endpoints]\nchat-completions='http://127.0.0.1:39999'\nresponses='http://127.0.0.1:39999'\n[providers.p.models.m]\neffort_map={chat-completions={xhigh='high'}}\n[providers.p.models.m.overrides]\nreasoning_options=[{type='effort',values=['high']}]\n";
        store.write_raw("tmax.toml", text.as_bytes()).unwrap();
        let file = config::load(&store).unwrap();
        let request = Request {
            command: vec!["model".into(), "inspect".into()],
            operands: vec!["p/m".into()],
            arguments: Default::default(),
            dry_run: false,
            if_revision: None,
        };
        let inspect = model_inspect(&store, &file, &request).unwrap();
        assert_eq!(
            inspect["configuration"]["effort_map"]["chat-completions"]["xhigh"],
            "high"
        );
        assert!(
            inspect["native_projection"]["pi"]["fields"]["thinkingLevelMap"]["xhigh"].is_null()
        );
        assert_eq!(
            inspect["gateway_projection"]["chat-completions"]["pi"]["fields"]["thinkingLevelMap"]["xhigh"],
            "xhigh"
        );
        assert!(
            inspect["gateway_projection"]["responses"]["pi"]["fields"]["thinkingLevelMap"]["xhigh"]
                .is_null()
        );
        assert_eq!(
            std::fs::read(store.root.join("tmax.toml")).unwrap(),
            text.as_bytes()
        );
    }

    #[tokio::test]
    async fn incomplete_native_entry_and_alias_advice_exclude_the_same_protocol_that_apply_rejects()
    {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().join("state"));
        let mut config = Config::empty();
        config.providers.insert(
            "p".into(),
            config::Provider {
                integration: Some("custom".into()),
                endpoints: [(
                    "chat-completions".into(),
                    "https://example.invalid/v1".into(),
                )]
                .into(),
                auth: Some(Auth::ApiKey {
                    key_ref: "not-resolved".into(),
                }),
                models: [
                    ("m".into(), config::Model::default()),
                    ("org/model".into(), config::Model::default()),
                ]
                .into(),
                ..Default::default()
            },
        );
        config.model_aliases.push(config::ModelAlias {
            candidate_reasoning_effort: Default::default(),
            id: "custom-name".into(),
            protocols: vec!["chat-completions".into()],
            candidates: vec!["p/m".into()],
            enabled: true,
            continuity: None,
            fallback: None,
        });
        config.agents.insert(
            "target".into(),
            config::AgentTarget {
                agent: "codex".into(),
                scope: directory.path().join("native"),
                providers: [(
                    "entry".into(),
                    config::NativeProvider {
                        provider: "p".into(),
                        models: vec![],
                    },
                )]
                .into(),
                default: None,
                roles: Default::default(),
            },
        );
        store
            .write_raw("tmax.toml", toml::to_string(&config).unwrap().as_bytes())
            .unwrap();
        crate::inputs::reconcile(&store, &Config::empty(), &config, &[]).unwrap();
        let original = std::fs::read(store.root.join("tmax.toml")).unwrap();
        for (id, entry, qualified) in [
            ("m", Some("entry"), "p/m"),
            ("org/model", Some("entry"), "p/org/model"),
            ("custom-name", None, "p/m"),
            ("p/m", None, "p/m"),
        ] {
            let mut arguments = std::collections::BTreeMap::from([
                ("protocol".into(), vec!["chat-completions".into()]),
                ("target".into(), vec!["target".into()]),
            ]);
            if let Some(entry) = entry {
                arguments.insert("agent-provider".into(), vec![entry.into()]);
            }
            let request = Request {
                command: vec!["model".into(), "explain".into()],
                operands: vec![id.into()],
                arguments,
                dry_run: false,
                if_revision: None,
            };
            let advice = explain(&store, &config, &request).await.unwrap();
            assert!(advice["selection"].is_null());
            assert_eq!(
                advice["excluded_candidates"][0]["qualified_model"],
                qualified
            );
            assert_eq!(
                advice["excluded_candidates"][0]["reason_code"],
                "incompatible"
            );
            assert!(
                advice["excluded_candidates"][0]["native_requirement"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("Responses")
            );
        }
        assert_eq!(
            std::fs::read(store.root.join("tmax.toml")).unwrap(),
            original
        );
        assert!(!directory.path().join("native").exists());
        let selection = config::ModelSelection {
            id: "m".into(),
            protocol: "chat-completions".into(),
        };
        let target = config.agents.get_mut("target").unwrap();
        target
            .providers
            .get_mut("entry")
            .unwrap()
            .models
            .push(selection);
        target.default = Some(config::DefaultReference {
            provider: "entry".into(),
            id: "m".into(),
            protocol: "chat-completions".into(),
            effort: None,
            native_effort: None,
        });
        store
            .write_raw("tmax.toml", toml::to_string(&config).unwrap().as_bytes())
            .unwrap();
        std::fs::create_dir(directory.path().join("native")).unwrap();
        assert_eq!(
            crate::agent_integration::apply(&store, &config, "target", true, None)
                .await
                .unwrap_err()
                .code,
            "incompatible"
        );
    }

    #[tokio::test]
    async fn ambiguous_native_explanation_scopes_fail_without_side_effects() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().join("absent"));
        for selectors in [
            vec![
                ("target", "target"),
                ("agent", "pi"),
                ("path", "/unused/native"),
            ],
            vec![("agent-provider", "entry")],
            vec![("agent", "pi")],
            vec![("path", "/unused/native")],
        ] {
            let mut arguments = std::collections::BTreeMap::from([(
                "protocol".into(),
                vec!["chat-completions".into()],
            )]);
            arguments.extend(
                selectors
                    .into_iter()
                    .map(|(key, value)| (key.into(), vec![value.into()])),
            );
            let request = Request {
                command: vec!["model".into(), "explain".into()],
                operands: vec!["custom-name".into()],
                arguments,
                dry_run: false,
                if_revision: None,
            };
            assert_eq!(
                explain(&store, &Config::empty(), &request)
                    .await
                    .unwrap_err()
                    .code,
                "invalid_arguments"
            );
            assert!(!store.root.exists());
        }
    }

    fn gateway_config() -> &'static str {
        "version=2\n[gateway]\nlisten='127.0.0.1:17840'\nkey_ref='secret:gw'\n[providers.up]\nintegration='custom'\n[providers.up.endpoints]\nresponses='http://127.0.0.1:39999'\n[providers.up.models.route]\n[providers.up.auth]\nmethod='api-key'\nkey_ref='secret:up'\n[[model_aliases]]\nid='route'\nprotocols=['responses']\ncandidates=['up/route']\n"
    }

    fn request(command: &[&str], operands: &[&str], arguments: &[(&str, &[&str])]) -> Request {
        Request {
            command: command.iter().map(|value| (*value).into()).collect(),
            operands: operands.iter().map(|value| (*value).into()).collect(),
            arguments: arguments
                .iter()
                .map(|(key, values)| {
                    (
                        (*key).into(),
                        values.iter().map(|value| (*value).into()).collect(),
                    )
                })
                .collect(),
            dry_run: false,
            if_revision: None,
        }
    }

    #[tokio::test]
    async fn gateway_provider_reports_source_and_children_are_not_concrete_models() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        store
            .write_raw("tmax.toml", gateway_config().as_bytes())
            .unwrap();
        let file = config::load(&store).unwrap();
        let list = provider_list(&store, &file, &request(&["provider", "list"], &[], &[]))
            .await
            .unwrap();
        let providers = list["providers"].as_array().unwrap();
        assert_eq!(
            providers
                .iter()
                .find(|provider| provider["id"] == "tmax")
                .unwrap()["source"],
            "gateway"
        );
        assert_eq!(
            providers
                .iter()
                .find(|provider| provider["id"] == "up")
                .unwrap()["source"],
            "upstream"
        );
        let inspect = provider_inspect(
            &store,
            &file,
            &request(&["provider", "inspect"], &["tmax"], &[]),
        )
        .await
        .unwrap();
        assert_eq!(inspect["source"], "gateway");
        assert_eq!(inspect["delivery"]["state"], "configured");
        assert_eq!(inspect["delivery"]["routes"], serde_json::json!(["route"]));
        assert_eq!(inspect["delivery"]["targets"], serde_json::json!([]));
        let models = model_list(&file.config, &request(&["model", "list"], &[], &[])).unwrap();
        let entries = models["models"].as_array().unwrap();
        let ids: Vec<&str> = entries
            .iter()
            .map(|entry| entry["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["up/route", "route"]);
        assert_eq!(entries[1]["kind"], "alias");
        let error = model_inspect(
            &store,
            &file,
            &request(&["model", "inspect"], &["tmax/route"], &[]),
        )
        .unwrap_err();
        assert_eq!(error.code, "invalid_reference");
        assert_eq!(
            error.message,
            "The gateway provider exposes the gateway's routes; inspect the public route name instead"
        );
        assert_eq!(error.field.as_deref(), Some("tmax/route"));
        let error = explain(
            &store,
            &file.config,
            &request(
                &["model", "explain"],
                &["tmax/route"],
                &[("protocol", &["responses"])],
            ),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "invalid_reference");
        assert_eq!(error.field.as_deref(), Some("tmax/route"));
        let alias = model_inspect(
            &store,
            &file,
            &request(&["model", "inspect"], &["route"], &[]),
        )
        .unwrap();
        assert_eq!(alias["kind"], "alias");
    }
}
