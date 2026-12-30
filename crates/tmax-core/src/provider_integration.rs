//! Provider integration for upstream model services.
use crate::{
    Error, Result,
    config::{Config, PROTOCOLS, Provider},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

pub const CONNECT_DEADLINE: Duration = Duration::from_secs(15);
pub const OBSERVATION_DEADLINE: Duration = Duration::from_secs(30);
/// The one integration whose destination is local configuration rather than a
/// fixed external product. Only the derived gateway provider uses it.
pub const GATEWAY_INTEGRATION: &str = "tmax-gateway";
pub fn integration_id(provider: &Provider) -> Result<&str> {
    if let Some(id) = provider.integration.as_deref() {
        if matches!(
            id,
            "custom"
                | "deepseek"
                | "opencode-go"
                | "codex-subscription"
                | "kimi-code-plan-cn"
                | "kimi-code-plan-global"
                | "glm-coding-plan"
                | "stepfun-token-plan"
                | "minimax-cn-coding-plan"
                | "minimax-coding-plan"
        ) || id == GATEWAY_INTEGRATION
        {
            return Ok(id);
        }
        return Err(
            Error::new("invalid_configuration", "Unknown integration ID").field("integration"),
        );
    }
    match provider.metadata.as_deref() {
        Some("deepseek") => Ok("deepseek"),
        Some("opencode-go") => Ok("opencode-go"),
        Some("openai-codex") => Ok("codex-subscription"),
        Some("kimi-code-plan-cn") => Ok("kimi-code-plan-cn"),
        Some("kimi-code-plan-global") => Ok("kimi-code-plan-global"),
        Some("minimax-cn-coding-plan") => Ok("minimax-cn-coding-plan"),
        Some("minimax-coding-plan") => Ok("minimax-coding-plan"),
        Some("stepfun-step-plan") => Ok("stepfun-token-plan"),
        _ => Err(Error::new(
            "invalid_configuration",
            "Explicit supported integration is required for this metadata selection",
        )
        .field("integration")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuotaDenial {
    pub window: Option<String>,
}

/// Statuses the OpenCode Go integration may use for a qualified quota denial.
/// This is integration knowledge: a generic 402 or 429 never qualifies.
pub(crate) fn quota_denial_candidate(provider: &Provider, status: u16) -> bool {
    matches!(status, 402 | 429) && integration_id(provider).ok() == Some("opencode-go")
}

pub(crate) fn quota_denial(provider: &Provider, status: u16, body: &[u8]) -> Option<QuotaDenial> {
    if !quota_denial_candidate(provider, status) {
        return None;
    }
    let body: Value = serde_json::from_slice(body).ok()?;
    match (status, body.get("error")?.get("type")?.as_str()?) {
        // The included Go allowance is exhausted; the optional window names
        // which allowance the provider reported.
        (429, "GoUsageLimitError") => {
            let window = body
                .get("metadata")
                .and_then(|metadata| metadata.get("limitName"))
                .and_then(Value::as_str)
                .filter(|name| matches!(*name, "rolling" | "weekly" | "monthly"))
                .map(str::to_owned);
            Some(QuotaDenial { window })
        }
        // "Use balance" is enabled but the funded balance is empty; the
        // provider supplies structured balance evidence and no window.
        (402, "invalid_request_error")
            if body
                .get("metadata")
                .and_then(|metadata| metadata.get("source"))
                .and_then(Value::as_str)
                == Some("go_balance") =>
        {
            Some(QuotaDenial { window: None })
        }
        _ => None,
    }
}
fn map(values: &[(&str, &str)]) -> BTreeMap<String, String> {
    values
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
pub fn fixed_endpoints(id: &str) -> Result<BTreeMap<String, String>> {
    Ok(match id {
        "deepseek" => map(&[
            ("chat-completions", "https://api.deepseek.com"),
            ("responses", "https://api.deepseek.com"),
            ("messages", "https://api.deepseek.com/anthropic"),
        ]),
        "opencode-go" => map(&[
            (
                "chat-completions",
                "https://opencode.ai/inference/go/openai/v1",
            ),
            ("responses", "https://opencode.ai/inference/go/openai/v1"),
            ("messages", "https://opencode.ai/inference/go/anthropic"),
        ]),
        "codex-subscription" => map(&[("responses", "https://chatgpt.com/backend-api/codex")]),
        "kimi-code-plan-cn" => map(&[
            ("chat-completions", "https://api.kimi.com/coding/v1"),
            ("responses", "https://api.kimi.com/coding/v1"),
            ("messages", "https://api.kimi.com/coding/"),
        ]),
        "kimi-code-plan-global" => map(&[
            ("chat-completions", "https://api.kimi.ai/coding/v1"),
            ("responses", "https://api.kimi.ai/coding/v1"),
            ("messages", "https://api.kimi.ai/coding/"),
        ]),
        "glm-coding-plan" => map(&[
            (
                "chat-completions",
                "https://open.bigmodel.cn/api/coding/paas/v4",
            ),
            ("responses", "https://open.bigmodel.cn/api/v1"),
            ("messages", "https://open.bigmodel.cn/api/anthropic"),
        ]),
        "stepfun-token-plan" => map(&[
            ("chat-completions", "https://api.stepfun.com/step_plan/v1"),
            ("responses", "https://api.stepfun.com/step_plan/v1"),
            ("messages", "https://api.stepfun.com/step_plan"),
        ]),
        "minimax-cn-coding-plan" => map(&[("messages", "https://api.minimaxi.com/anthropic")]),
        "minimax-coding-plan" => map(&[("messages", "https://api.minimax.io/anthropic")]),
        // The gateway destination is the locally configured listen address.
        "custom" | "tmax-gateway" => BTreeMap::new(),
        _ => return Err(Error::new("invalid_arguments", "Unknown integration ID")),
    })
}
pub fn valid_base(base: &str) -> Result<()> {
    let u = url::Url::parse(base).map_err(|_| {
        Error::new(
            "invalid_configuration",
            "Endpoint must be an absolute permitted URL",
        )
    })?;
    let local = u.host_str().is_some_and(|h| {
        h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|i| i.is_loopback())
    });
    if u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || !(u.scheme() == "https" || (u.scheme() == "http" && local))
    {
        return Err(Error::new(
            "invalid_configuration",
            "Endpoint must use HTTPS or an explicitly local HTTP destination, without credentials, query or fragment",
        ));
    }
    Ok(())
}
pub fn resolve(provider: &Provider) -> Result<BTreeMap<String, String>> {
    let id = integration_id(provider)?;
    let local_destination = id == "custom" || id == GATEWAY_INTEGRATION;
    if !local_destination && !provider.endpoints.is_empty() {
        return Err(Error::new(
            "invalid_configuration",
            "Known integrations do not accept endpoints; clear endpoints",
        )
        .field("endpoints"));
    }
    if local_destination {
        for (p, b) in &provider.endpoints {
            if !PROTOCOLS.contains(&p.as_str()) {
                return Err(Error::new(
                    "invalid_configuration",
                    "Unknown endpoint protocol",
                ));
            }
            valid_base(b)?;
        }
        if provider.endpoints.is_empty() {
            return Err(if id == GATEWAY_INTEGRATION {
                Error::new(
                    "invalid_configuration",
                    "The gateway provider requires one protocol base derived from the gateway listen address",
                )
                .field("endpoints")
            } else {
                Error::new(
                    "invalid_configuration",
                    "Custom integration requires explicit protocol bases",
                )
                .field("endpoints")
            });
        }
        return Ok(provider.endpoints.clone());
    }
    fixed_endpoints(id)
}
pub fn endpoint_view(provider: &Provider) -> Result<Value> {
    let id = integration_id(provider)?;
    let endpoints = resolve(provider)?;
    let source = if id == "custom" || id == GATEWAY_INTEGRATION {
        "explicit_bases"
    } else {
        "integration"
    };
    let kind = if id == "custom" { "custom" } else { "known" };
    Ok(
        json!({"kind":kind,"source":source,"unavailable_protocols":PROTOCOLS.into_iter().filter(|p|!endpoints.contains_key(*p)).collect::<Vec<_>>(),"endpoints":endpoints}),
    )
}
pub fn operation_path(protocol: &str) -> Result<&'static str> {
    match protocol {
        "chat-completions" => Ok("/chat/completions"),
        "responses" => Ok("/responses"),
        "messages" => Ok("/v1/messages"),
        _ => Err(Error::new(
            "invalid_arguments",
            "Unsupported native protocol",
        )),
    }
}
fn operation_queries(protocol: &str) -> &'static [Option<&'static str>] {
    match protocol {
        // Installed Pi 1.2.0 uses @anthropic-ai/sdk 0.129.0's beta Messages
        // creation path. The official SDK sends this selector independently
        // of anthropic-beta feature headers, for streaming and nonstreaming.
        "messages" => &[None, Some("beta=true")],
        _ => &[None],
    }
}
pub fn inference_protocol(method: &str, path: &str, query: Option<&str>) -> Option<&'static str> {
    if method != "POST" {
        return None;
    }
    let protocol = match path {
        "/chat/completions" | "/v1/chat/completions" => "chat-completions",
        "/responses" | "/v1/responses" => "responses",
        "/v1/messages" => "messages",
        _ => return None,
    };
    operation_queries(protocol)
        .contains(&query)
        .then_some(protocol)
}
pub fn protocols(provider: &Provider) -> Result<Vec<String>> {
    Ok(resolve(provider)?.into_keys().collect())
}
pub fn check_request(provider: &Provider, protocol: &str) -> Result<()> {
    if !resolve(provider)?.contains_key(protocol) {
        return Err(Error::new(
            "endpoint_unavailable",
            "This provider has no endpoint for the requested native protocol",
        ));
    }
    Ok(())
}
pub fn client(config: &Config) -> Result<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .no_proxy()
        .retry(reqwest::retry::never())
        .connect_timeout(CONNECT_DEADLINE)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("tmax/", env!("CARGO_PKG_VERSION")));
    if let Some(n) = &config.network {
        let mut url = url::Url::parse(&n.proxy_url)
            .map_err(|_| Error::new("invalid_configuration", "Invalid outbound proxy URL"))?;
        if url.scheme() == "socks5" {
            url.set_scheme("socks5h")
                .map_err(|_| Error::new("invalid_configuration", "Invalid SOCKS proxy"))?;
        }
        b = b.proxy(
            reqwest::Proxy::all(url.as_str())
                .map_err(|_| Error::new("invalid_configuration", "Invalid outbound proxy URL"))?,
        );
    }
    b.build().map_err(|_| {
        Error::new(
            "operation_failed",
            "Cannot initialize the configured outbound transport",
        )
    })
}
pub fn registry() -> Value {
    json!(
        [
            "custom",
            "deepseek",
            "opencode-go",
            "codex-subscription",
            "kimi-code-plan-cn",
            "kimi-code-plan-global",
            "glm-coding-plan",
            "stepfun-token-plan",
            "minimax-cn-coding-plan",
            "minimax-coding-plan"
        ]
        .into_iter()
        .map(|id| inspect(id).expect("built-in integration"))
        .collect::<Vec<_>>()
    )
}
pub fn inspect(id: &str) -> Result<Value> {
    let endpoints = fixed_endpoints(id)?;
    let setup = if id == "custom" {
        "explicit_bases"
    } else {
        "fixed"
    };
    let protocols: Vec<_> = if id == "custom" {
        PROTOCOLS.iter().map(|p| p.to_string()).collect()
    } else {
        endpoints.keys().cloned().collect()
    };
    let mut operations:Vec<_>=protocols.iter().map(|p|json!({"protocol":p,"method":"POST","path_template":operation_path(p).expect("registry protocol"),"query_variants":operation_queries(p),"transport":"http","streaming":"sse","requires_original_binding":false})).collect();
    if id == "codex-subscription" {
        operations.push(json!({"protocol":"responses","method":"GET","path_template":"/models","transport":"http","requires_original_binding":false,"purpose":"native_model_discovery"}));
    }
    if id == "deepseek" {
        operations.push(json!({"protocol":null,"method":"GET","path_template":"/models","url":DEEPSEEK_MODELS_DESTINATION.url,"transport":"http","requires_original_binding":false,"purpose":"model_discovery","source":DEEPSEEK_MODELS_DESTINATION.source,"source_contract":DEEPSEEK_MODELS_DESTINATION.contract}));
    }
    if id == "opencode-go" {
        operations.push(json!({"protocol":null,"method":"GET","path_template":"/zen/go/v1/usage","url":GO_USAGE_DESTINATION.url,"transport":"http","requires_original_binding":false,"purpose":"quota","source":GO_USAGE_DESTINATION.source,"source_contract":GO_USAGE_DESTINATION.contract}));
    }
    let quota = match id {
        "kimi-code-plan-cn" => Some((KIMI_USAGE_DESTINATION, "/usages", "bearer")),
        "kimi-code-plan-global" => Some((KIMI_GLOBAL_USAGE_DESTINATION, "/usages", "bearer")),
        "glm-coding-plan" => Some((
            GLM_MONITOR_DESTINATION,
            "/api/monitor/usage/quota/limit",
            "raw_key",
        )),
        "stepfun-token-plan" => Some((STEPFUN_USAGE_DESTINATION, "/step_plan/v1/usage", "bearer")),
        "minimax-cn-coding-plan" => Some((
            MINIMAX_CN_REMAINS_DESTINATION,
            "/v1/token_plan/remains",
            "bearer",
        )),
        "minimax-coding-plan" => Some((
            MINIMAX_REMAINS_DESTINATION,
            "/v1/token_plan/remains",
            "bearer",
        )),
        _ => None,
    };
    if let Some((destination, path, authorization)) = quota {
        operations.push(json!({"protocol":null,"method":"GET","path_template":path,"url":destination.url,"transport":"http","requires_original_binding":false,"purpose":"quota","source":destination.source,"source_contract":destination.contract,"authorization":authorization}));
    }
    let auth = if id == "codex-subscription" {
        vec!["login"]
    } else if matches!(id, "kimi-code-plan-cn" | "kimi-code-plan-global") {
        vec!["api-key", "login"]
    } else {
        vec!["api-key"]
    };
    Ok(
        json!({"id":id,"integration":id,"protocols":protocols,"endpoint_setup":setup,"authentication_methods":auth,"endpoint_support":{"kind":if id=="custom"{"custom"}else{"known"},"setup":setup,"endpoints":endpoints,"operations":operations},"login_sources":crate::agent_integration::login_source_agents(id),"provider_input_capabilities":[],"public_reset_input":if id=="codex-subscription"{json!({"source":"codex-resets","kind":"reset","scope":"codex","endpoint":"https://codex-resets.com/index.md"})}else{Value::Null},"support":{"documentation":"documented","runtime_verification":"unknown","version_range":null},"restrictions":match id{"codex-subscription"=>json!(["Native owner retains tokens and refresh","Gateway requires authorized managed policy and established native identity"]),"opencode-go"=>json!(["Truthful coding-client and stable native conversation identity on every inference request","Quota GET provides consumed-only percentages and reset announcements, with unqualified freshness and no priority-rule inputs; renewal remains unknown (Console or explicit manual information)"]),"kimi-code-plan-cn" | "kimi-code-plan-global"=>json!(["Personal interactive coding only; no identity spoofing","Regional alternatives require explicit selection","Native omp OAuth cannot be copied to other consumers"]),"glm-coding-plan"=>json!(["Domestic plan scope only; international z.ai bases are not interchangeable","Monitor quota rows keep raw labels with unqualified unit and reset encodings","No monitor field becomes a rule input, renewal fact, or per-model allowance copy"]),"stepfun-token-plan"=>json!(["Plan-route billing only; standard /v1 API fallback is prohibited","Usage read is runtime-qualified and undocumented; parsing fails closed on schema drift","Qualified model scope: step-5, step-5-preview, deepseek-v4.1-flash"]),"minimax-cn-coding-plan" | "minimax-coding-plan"=>json!(["Quota display is percent-only; counter units are unpublished","Status enums and zero totals never mean unlimited or no active plan","Regional hosts require explicit selection and are not interchangeable"]),_=>json!([])}}),
    )
}
pub async fn refresh(
    store: &crate::storage::Store,
    config: &Config,
    provider_id: &str,
    scope: &str,
    dry_run: bool,
) -> Result<Value> {
    crate::observations::refresh(store, config, provider_id, scope, dry_run).await
}

/// The integration owns non-inference destinations; never derive these from a model base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthStyle {
    Bearer,
    RawKey,
}
#[derive(Clone, Copy, Debug)]
pub struct ObservationDestination<'a> {
    pub source: &'static str,
    pub url: &'a str,
    pub auth: AuthStyle,
    pub contract: &'static str,
}

const GO_USAGE_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    source: "go_usage_api",
    url: "https://opencode.ai/zen/go/v1/usage",
    contract: "opencode_go_usage_2026_10_23",
    auth: AuthStyle::Bearer,
};

const DEEPSEEK_MODELS_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    source: "official_models_api",
    url: "https://api.deepseek.com/models",
    contract: "deepseek_models_v1",
    auth: AuthStyle::Bearer,
};
const KIMI_USAGE_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    source: "kimi_usage_api",
    url: "https://api.kimi.com/coding/v1/usages",
    contract: "kimi_coding_usage_2026_10_28",
    auth: AuthStyle::Bearer,
};
const KIMI_GLOBAL_USAGE_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    url: "https://api.kimi.ai/coding/v1/usages",
    ..KIMI_USAGE_DESTINATION
};
const GLM_MONITOR_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    source: "glm_monitor_api",
    url: "https://open.bigmodel.cn/api/monitor/usage/quota/limit",
    contract: "glm_monitor_quota_2026_10_28",
    auth: AuthStyle::RawKey,
};
const STEPFUN_USAGE_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    source: "stepfun_usage_api",
    url: "https://api.stepfun.com/step_plan/v1/usage",
    contract: "stepfun_usage_v1_2026_10_28",
    auth: AuthStyle::Bearer,
};
const MINIMAX_REMAINS_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    source: "minimax_plan_remains_api",
    url: "https://api.minimax.io/v1/token_plan/remains",
    contract: "minimax_token_plan_remains_2026_10_28",
    auth: AuthStyle::Bearer,
};
const MINIMAX_CN_REMAINS_DESTINATION: ObservationDestination<'static> = ObservationDestination {
    url: "https://api.minimaxi.com/v1/token_plan/remains",
    ..MINIMAX_REMAINS_DESTINATION
};

pub fn observation_destination(
    provider: &Provider,
    scope: &str,
) -> Result<Option<ObservationDestination<'static>>> {
    resolve(provider)?;
    Ok(match (integration_id(provider)?, scope) {
        ("deepseek", "auth" | "quota") => Some(ObservationDestination {
            source: "official_balance_api",
            url: "https://api.deepseek.com/user/balance",
            contract: "deepseek_balance_v1",
            auth: AuthStyle::Bearer,
        }),
        ("deepseek", "models") => Some(DEEPSEEK_MODELS_DESTINATION),
        ("opencode-go", "auth" | "models") => Some(ObservationDestination {
            source: "official_models_api",
            url: "https://opencode.ai/inference/go/v1/models",
            contract: "opencode_go_models_v1",
            auth: AuthStyle::Bearer,
        }),
        ("opencode-go", "quota") => Some(GO_USAGE_DESTINATION),
        ("kimi-code-plan-cn", "quota") => Some(KIMI_USAGE_DESTINATION),
        ("kimi-code-plan-global", "quota") => Some(KIMI_GLOBAL_USAGE_DESTINATION),
        ("glm-coding-plan", "quota") => Some(GLM_MONITOR_DESTINATION),
        ("stepfun-token-plan", "quota") => Some(STEPFUN_USAGE_DESTINATION),
        ("minimax-cn-coding-plan", "quota") => Some(MINIMAX_CN_REMAINS_DESTINATION),
        ("minimax-coding-plan", "quota") => Some(MINIMAX_REMAINS_DESTINATION),
        _ => None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuotaAccessWindow {
    pub window: String,
    pub access_state: &'static str,
    pub reset_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuotaAccess {
    pub coverage: Option<Vec<String>>,
    pub windows: Vec<QuotaAccessWindow>,
}

pub(crate) fn quota_access(source: &str, data: &Value) -> Option<QuotaAccess> {
    if source == "official_balance_api" {
        return balance_quota_access(data);
    }
    if source != GO_USAGE_DESTINATION.source {
        return None;
    }
    let usage = data.get("usage")?;
    let windows = ["rolling", "weekly", "monthly"]
        .into_iter()
        .map(|name| {
            let window = usage.get(name)?;
            let access_state = match window.get("status")?.as_str()? {
                "ok" => "available",
                "rate-limited" => "rate-limited",
                _ => return None,
            };
            let reset_at = window.get("resetsAt")?.as_str().filter(|s| !s.is_empty())?;
            Some(QuotaAccessWindow {
                window: name.to_owned(),
                access_state,
                reset_at: reset_at.to_owned(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(QuotaAccess {
        coverage: None,
        windows,
    })
}

/// Normalized availability of one official balance fact: one access state for
/// every reported currency. A balance fact carries no reset clock, so the reset
/// field stays empty and unqualified and no guard decision can read it.
fn balance_quota_access(data: &Value) -> Option<QuotaAccess> {
    let available = data.get("is_available").and_then(Value::as_bool)?;
    let windows = data
        .get("balance_infos")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|item| {
            let currency = item.get("currency").and_then(Value::as_str)?;
            Some(QuotaAccessWindow {
                window: balance_window_identity(currency),
                access_state: if available {
                    "available"
                } else {
                    "unavailable"
                },
                reset_at: String::new(),
            })
        })
        .collect();
    Some(QuotaAccess {
        coverage: None,
        windows,
    })
}

/// One balance window identity per reported currency. The display label and the
/// access window share it, so an access state never matches another currency.
fn balance_window_identity(currency: &str) -> String {
    format!("balance-{currency}")
}

/// Surface-neutral display projection of one normalized quota fact. It owns
/// which retained provider fields mean a window, a percentage basis, counters,
/// or reset evidence; surfaces own wording, layout, and localization.
pub(crate) fn quota_display(source: &str, data: &Value) -> Option<Value> {
    let (plan, rows, notes) = match source {
        "go_usage_api" => (
            Value::Null,
            go_display_rows(data),
            vec!["percent_consumed_floored"],
        ),
        "kimi_usage_api" => (
            Value::Null,
            kimi_display_rows(data),
            vec!["counters_unit_unqualified", "usage_and_limits_may_overlap"],
        ),
        "glm_monitor_api" => (
            json!({"level": data["data"]["level"]}),
            glm_display_rows(data),
            vec!["fields_unqualified"],
        ),
        "minimax_plan_remains_api" => (
            Value::Null,
            minimax_display_rows(data),
            vec!["status_enums_unqualified"],
        ),
        "stepfun_usage_api" => (
            stepfun_display_plan(data),
            stepfun_display_rows(data),
            vec!["credit_not_tokens"],
        ),
        _ => return None,
    };
    Some(json!({"plan":plan,"rows":rows,"notes":notes}))
}

/// Surface-neutral display projection of one normalized official balance fact:
/// one remaining-credit row per reported currency. Exact decimal strings stay
/// verbatim, and no percentage, conversion, or sum is computed; a balance has no
/// window or reset clock.
pub(crate) fn balance_display(source: &str, data: &Value) -> Option<Value> {
    if source != "official_balance_api" {
        return None;
    }
    let rows = data
        .get("balance_infos")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|item| {
            let currency = item.get("currency").and_then(Value::as_str)?;
            let mut counters = serde_json::Map::new();
            counters.insert("currency".into(), json!(currency));
            for field in ["total_balance", "granted_balance", "topped_up_balance"] {
                counters.insert(field.into(), item.get(field)?.clone());
            }
            Some(json!({
                "label": {"key": balance_window_identity(currency)},
                "basis": "credit",
                "percent": Value::Null,
                "counters": counters,
                "unit": currency,
                "reset": {"kind": "none"},
            }))
        })
        .collect::<Vec<_>>();
    Some(json!({
        "plan": Value::Null,
        "rows": rows,
        "notes": ["balance_not_token_allowance"],
    }))
}

fn go_display_rows(data: &Value) -> Vec<Value> {
    ["rolling", "weekly", "monthly"]
        .into_iter()
        .filter_map(|name| {
            let window = data.get("usage")?.get(name)?;
            Some(json!({
                "label": {"key": name},
                "basis": "consumed_percent",
                "percent": window.get("percent")?,
                "status": window.get("status")?,
                "reset": {"kind": "announced", "at": window.get("resetsAt")?},
            }))
        })
        .collect()
}
fn kimi_counters(detail: &Value) -> Option<Value> {
    let mut counters = serde_json::Map::new();
    for field in ["limit", "used", "remaining"] {
        if let Some(value) = detail.get(field).and_then(Value::as_str) {
            counters.insert(field.into(), json!(value));
        }
    }
    (!counters.is_empty()).then_some(Value::Object(counters))
}
fn kimi_reset(detail: &Value) -> Value {
    detail
        .get("resetTime")
        .and_then(Value::as_str)
        .map(|at| json!({"kind": "provider_timestamp", "at": at}))
        .unwrap_or_else(|| json!({"kind": "absent"}))
}
fn kimi_display_rows(data: &Value) -> Vec<Value> {
    let mut rows = Vec::new();
    if let Some(usage) = data.get("usage")
        && let Some(counters) = kimi_counters(usage)
    {
        rows.push(json!({
            "label": {"key": "weekly_allowance"},
            "basis": "counters",
            "counters": counters,
            "reset": kimi_reset(usage),
        }));
    }
    if let Some(limits) = data.get("limits").and_then(Value::as_array) {
        for row in limits {
            let detail = row.get("detail").unwrap_or(&Value::Null);
            let Some(counters) = kimi_counters(detail) else {
                continue;
            };
            let window = row.get("window");
            let mut label = serde_json::Map::new();
            label.insert("key".into(), json!("duration"));
            for field in ["duration", "timeUnit"] {
                if let Some(value) = window.and_then(|window| window.get(field)) {
                    label.insert(
                        if field == "timeUnit" { "unit" } else { field }.into(),
                        value.clone(),
                    );
                }
            }
            rows.push(json!({
                "label": label,
                "basis": "counters",
                "counters": counters,
                "reset": kimi_reset(detail),
            }));
        }
    }
    rows
}
fn glm_display_rows(data: &Value) -> Vec<Value> {
    data.get("data")
        .and_then(|data| data.get("limits"))
        .and_then(Value::as_array)
        .map(|limits| {
            limits
                .iter()
                .filter_map(|row| {
                    let kind = row.get("type").and_then(Value::as_str)?;
                    let mut display = serde_json::Map::new();
                    display.insert(
                        "label".into(),
                        json!({"key": "limit", "type": kind, "unit": row.get("unit").cloned(), "number": row.get("number").cloned()}),
                    );
                    if let Some(percent) = row.get("percentage") {
                        display.insert("basis".into(), json!("consumed_percent"));
                        display.insert("percent".into(), percent.clone());
                    } else {
                        display.insert("basis".into(), json!("counters"));
                    }
                    let mut counters = serde_json::Map::new();
                    for field in ["usage", "currentValue", "remaining"] {
                        if let Some(value) = row.get(field) {
                            counters.insert(field.into(), value.clone());
                        }
                    }
                    if !counters.is_empty() {
                        display.insert("counters".into(), Value::Object(counters));
                    }
                    display.insert(
                        "reset".into(),
                        row.get("nextResetTime")
                            .map(|raw| json!({"kind": "unqualified_epoch_millis", "raw": raw, "encoding": "epoch_milliseconds_unqualified"}))
                            .unwrap_or_else(|| json!({"kind": "absent"})),
                    );
                    Some(Value::Object(display))
                })
                .collect()
        })
        .unwrap_or_default()
}
fn minimax_display_rows(data: &Value) -> Vec<Value> {
    let mut rows = Vec::new();
    let Some(items) = data.get("model_remains").and_then(Value::as_array) else {
        return rows;
    };
    for item in items {
        let Some(name) = item.get("model_name").and_then(Value::as_str) else {
            continue;
        };
        // Video is subject only to the weekly window; no interval row is invented.
        let windows: &[(&str, &str, &str, &str)] = if name == "video" {
            &[(
                "weekly",
                "current_weekly_remaining_percent",
                "current_weekly_status",
                "weekly_end_time",
            )]
        } else {
            &[
                (
                    "interval",
                    "current_interval_remaining_percent",
                    "current_interval_status",
                    "end_time",
                ),
                (
                    "weekly",
                    "current_weekly_remaining_percent",
                    "current_weekly_status",
                    "weekly_end_time",
                ),
            ]
        };
        for (window, percent_field, status_field, end_field) in windows {
            let Some(percent) = item.get(*percent_field) else {
                continue;
            };
            rows.push(json!({
                "label": {"key": "bucket", "name": name, "window": window},
                "basis": "remaining_percent",
                "percent": percent,
                "status": item.get(*status_field),
                "reset": {"kind": "window_end", "raw": item.get(*end_field), "encoding": "epoch_milliseconds"},
            }));
        }
    }
    rows
}
fn stepfun_display_plan(data: &Value) -> Value {
    let plan = &data["plan"];
    let mut out = serde_json::Map::new();
    for field in ["state", "family", "name"] {
        if let Some(value) = plan.get(field).and_then(Value::as_str) {
            out.insert(field.into(), json!(value));
        }
    }
    if let Some(expires) = plan
        .get("subscription")
        .and_then(|value| value.get("expires_at_ms"))
    {
        out.insert("expires_at_ms".into(), expires.clone());
    }
    Value::Object(out)
}
fn stepfun_display_rows(data: &Value) -> Vec<Value> {
    data["quota"]["credit_buckets"]
        .as_array()
        .map(|buckets| {
            buckets
                .iter()
                .filter_map(|bucket| {
                    let mut counters = serde_json::Map::new();
                    for field in ["remaining", "total"] {
                        if let Some(value) = bucket.get(field).and_then(Value::as_str) {
                            counters.insert(field.into(), json!(value));
                        }
                    }
                    if counters.is_empty() {
                        return None;
                    }
                    let mut row = serde_json::Map::new();
                    row.insert(
                        "label".into(),
                        json!({"key": "credit", "kind": bucket.get("type").cloned()}),
                    );
                    row.insert("basis".into(), json!("credit"));
                    row.insert("counters".into(), Value::Object(counters));
                    row.insert(
                        "reset".into(),
                        bucket
                            .get("resets_at_ms")
                            .map(|raw| json!({"kind": "window_end", "raw": raw, "encoding": "epoch_milliseconds"}))
                            .unwrap_or_else(|| json!({"kind": "absent"})),
                    );
                    if let Some(expires) = bucket.get("expires_at_ms") {
                        row.insert(
                            "expiry".into(),
                            json!({"raw": expires, "encoding": "epoch_milliseconds"}),
                        );
                    }
                    Some(Value::Object(row))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) struct AcquiredObservation {
    pub data: Value,
    pub status: u16,
}

pub(crate) async fn acquire_observation(
    store: &crate::storage::Store,
    config: &Config,
    provider: &Provider,
    destination: ObservationDestination<'_>,
) -> Result<AcquiredObservation> {
    let observation = async {
        let Some(crate::config::Auth::ApiKey { key_ref }) = &provider.auth else {
            return Err(Error::new(
                "credential_unavailable",
                "Selected API key is unavailable",
            ));
        };
        let key = crate::secrets::get(store, key_ref)?;
        let key = std::str::from_utf8(&key).map_err(|_| {
            Error::new(
                "credential_unavailable",
                "Selected key encoding is unusable",
            )
        })?;
        let request = client(config)?.get(destination.url);
        let request = match destination.auth {
            AuthStyle::Bearer => request.bearer_auth(key),
            AuthStyle::RawKey => request.header(
                reqwest::header::AUTHORIZATION,
                reqwest::header::HeaderValue::from_str(key).map_err(|_| {
                    Error::new(
                        "credential_unavailable",
                        "Selected key encoding is unusable",
                    )
                })?,
            ),
        };
        let response = request
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| Error::new("transport_error", "Provider observation transport failed"))?;
        let status = response.status().as_u16();
        if !response.status().is_success() {
            return Err(Error::new(
                "upstream_rejection",
                "Provider observation was rejected",
            ));
        }
        let limit = if [
            GO_USAGE_DESTINATION.source,
            KIMI_USAGE_DESTINATION.source,
            GLM_MONITOR_DESTINATION.source,
            STEPFUN_USAGE_DESTINATION.source,
            MINIMAX_REMAINS_DESTINATION.source,
        ]
        .contains(&destination.source)
        {
            64 * 1024
        } else {
            4 * 1024 * 1024
        };
        let bytes = read_bounded(response, limit).await?;
        let body: Value = serde_json::from_slice(&bytes).map_err(|_| {
            Error::new(
                "source_format_error",
                "Provider observation representation is unsupported",
            )
        })?;
        let data = normalize_observation(destination.source, &body)?;
        Ok(AcquiredObservation { data, status })
    };
    tokio::time::timeout(OBSERVATION_DEADLINE, observation)
        .await
        .map_err(|_| {
            Error::new(
                "observation_deadline",
                "Provider observation deadline elapsed",
            )
        })?
}

pub(crate) fn normalize_observation(source: &str, body: &Value) -> Result<Value> {
    if source == "official_balance_api" {
        return normalize_balance(body);
    }
    if source == GO_USAGE_DESTINATION.source {
        return normalize_go_usage(body);
    }
    if source == KIMI_USAGE_DESTINATION.source {
        return normalize_kimi_usage(body);
    }
    if source == GLM_MONITOR_DESTINATION.source {
        return normalize_glm_monitor(body);
    }
    if source == STEPFUN_USAGE_DESTINATION.source {
        return normalize_stepfun_usage(body);
    }
    if source == MINIMAX_REMAINS_DESTINATION.source {
        return normalize_minimax_remains(body);
    }
    if source != "official_models_api" {
        return Err(Error::new(
            "source_format_error",
            "Unknown provider observation source",
        ));
    }
    let models = body.get("data").and_then(Value::as_array).ok_or_else(|| {
        Error::new(
            "source_format_error",
            "Model discovery representation is unsupported",
        )
    })?;
    if models.len() > 10000 {
        return Err(Error::new(
            "source_format_error",
            "Model discovery exceeds its bounded record capacity",
        ));
    }
    let mut ids = Vec::with_capacity(models.len());
    for model in models {
        let id = model
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control))
            .ok_or_else(|| {
                Error::new(
                    "source_format_error",
                    "Discovered model identity is invalid",
                )
            })?;
        ids.push(id);
    }
    Ok(json!({"models":ids,"registered_models":[],"registration":"not_performed"}))
}
async fn read_bounded(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| Error::new("transport_error", "Provider observation body interrupted"))?
    {
        if body.len() + chunk.len() > limit {
            return Err(Error::new(
                "source_format_error",
                "Provider observation exceeds its finite size limit",
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
fn normalize_go_usage(body: &Value) -> Result<Value> {
    let invalid = || {
        Error::new(
            "source_format_error",
            "Go usage window representation is unsupported",
        )
    };
    let usage = body
        .get("usage")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let mut windows = serde_json::Map::new();
    for name in ["rolling", "weekly", "monthly"] {
        let window = usage
            .get(name)
            .and_then(Value::as_object)
            .ok_or_else(invalid)?;
        // `ok` and `rate-limited` are current provider statuses. Retain the
        // verbatim status; historical or unknown enums are not the current wire
        // contract. Percentages are consumed, floored integers, not exact
        // remaining allowance, and no published maximum is assumed.
        let status = window
            .get("status")
            .and_then(Value::as_str)
            .filter(|s| matches!(*s, "ok" | "rate-limited"))
            .ok_or_else(invalid)?;
        let percent = window
            .get("percent")
            .and_then(Value::as_u64)
            .ok_or_else(invalid)?;
        let reset = window
            .get("resetsAt")
            .and_then(Value::as_str)
            .filter(|s| s.len() <= 64 && s.contains('T') && s.ends_with('Z'))
            .ok_or_else(invalid)?;
        crate::inputs::ExactInstant::parse(reset).map_err(|_| invalid())?;
        windows.insert(
            name.into(),
            json!({"status":status,"percent":percent,"resetsAt":reset}),
        );
    }
    Ok(
        json!({"usage":windows,"percent_basis":"consumed","percent_precision":"floored","reset_basis":"announcement"}),
    )
}
fn normalize_balance(body: &Value) -> Result<Value> {
    let available = body
        .get("is_available")
        .and_then(Value::as_bool)
        .ok_or_else(|| Error::new("observation_failed", "Balance availability field missing"))?;
    let list = body
        .get("balance_infos")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::new("observation_failed", "Balance entries missing"))?;
    let mut result = Vec::new();
    for item in list {
        let currency = item
            .get("currency")
            .and_then(Value::as_str)
            .filter(|v| v.len() == 3 && v.bytes().all(|c| c.is_ascii_uppercase()))
            .ok_or_else(|| Error::new("observation_failed", "Balance currency unsupported"))?;
        let mut row = json!({"currency":currency});
        for field in ["total_balance", "granted_balance", "topped_up_balance"] {
            let v = item
                .get(field)
                .and_then(Value::as_str)
                .filter(|v| crate::config::decimal(v.strip_prefix('-').unwrap_or(v)))
                .ok_or_else(|| {
                    Error::new("observation_failed", "Balance decimal field unsupported")
                })?;
            row[field] = json!(v);
        }
        result.push(row);
    }
    Ok(json!({"is_available":available,"balance_infos":result}))
}

fn plain_str(value: &Value, max: usize) -> Option<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control))
}
fn decimal_str<'a>(object: &'a serde_json::Map<String, Value>, field: &str) -> Option<&'a str> {
    object
        .get(field)
        .and_then(Value::as_str)
        .filter(|v| !v.starts_with('-') && crate::config::decimal(v))
}
fn kimi_usage_fields(value: &Value) -> serde_json::Map<String, Value> {
    let mut fields = serde_json::Map::new();
    let Some(object) = value.as_object() else {
        return fields;
    };
    for field in ["limit", "used", "remaining"] {
        if let Some(counter) = decimal_str(object, field) {
            fields.insert(field.into(), json!(counter));
        }
    }
    // A reset alone cannot replace a previously useful allowance observation.
    if !fields.is_empty()
        && let Some(reset) = object
            .get("resetTime")
            .and_then(Value::as_str)
            .filter(|reset| crate::inputs::ExactInstant::parse(reset).is_ok())
    {
        fields.insert("resetTime".into(), json!(reset));
    }
    fields
}

fn normalize_kimi_usage(body: &Value) -> Result<Value> {
    let usage = kimi_usage_fields(&body["usage"]);
    let mut windows = Vec::new();
    if let Some(limits) = body.get("limits").and_then(Value::as_array) {
        for row in limits {
            let detail = kimi_usage_fields(&row["detail"]);
            if detail.is_empty() {
                continue;
            }
            let mut window = serde_json::Map::new();
            if let Some(duration) = row["window"]["duration"].as_u64() {
                window.insert("duration".into(), json!(duration));
            }
            if let Some(unit) = plain_str(&row["window"]["timeUnit"], 64) {
                window.insert("timeUnit".into(), json!(unit));
            }
            windows.push(json!({"window": window, "detail": detail}));
        }
    }
    if usage.is_empty() && windows.is_empty() {
        return Err(Error::new(
            "source_format_error",
            "Kimi usage contains no recognizable allowance counters",
        ));
    }
    Ok(json!({"usage":usage,"limits":windows,
        "counter_unit":"unqualified","reset_basis":"provider_timestamp"}))
}
fn normalize_glm_monitor(body: &Value) -> Result<Value> {
    let invalid = || {
        Error::new(
            "source_format_error",
            "GLM monitor quota representation is unsupported",
        )
    };
    // HTTP 200 carries business errors; semantic success is the only gate.
    if body.get("success").and_then(Value::as_bool) != Some(true)
        || body.get("code").and_then(Value::as_i64) != Some(200)
    {
        return Err(Error::new(
            "upstream_rejection",
            "GLM monitor quota request was rejected",
        ));
    }
    let data = body
        .get("data")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let level = plain_str(data.get("level").ok_or_else(invalid)?, 64).ok_or_else(invalid)?;
    let limits = data
        .get("limits")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty() && rows.len() <= 16)
        .ok_or_else(invalid)?;
    let mut rows = Vec::with_capacity(limits.len());
    let mut seen = std::collections::BTreeSet::new();
    for row in limits {
        let row = row.as_object().ok_or_else(invalid)?;
        let kind = row
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?;
        if !matches!(kind, "TOKENS_LIMIT" | "TIME_LIMIT" | "CREDIT_LIMIT") {
            return Err(invalid());
        }
        let unit = row
            .get("unit")
            .and_then(Value::as_u64)
            .ok_or_else(invalid)?;
        let number = row
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(invalid)?;
        if !seen.insert((kind, unit, number)) {
            return Err(invalid());
        }
        let mut out = serde_json::Map::new();
        out.insert("type".into(), json!(kind));
        out.insert("unit".into(), json!(unit));
        out.insert("number".into(), json!(number));
        if let Some(percent) = row.get("percentage") {
            out.insert(
                "percentage".into(),
                json!(percent.as_u64().ok_or_else(invalid)?),
            );
        }
        let mut counters = 0;
        for field in ["usage", "currentValue", "remaining"] {
            if let Some(value) = row.get(field) {
                out.insert(field.into(), json!(value.as_u64().ok_or_else(invalid)?));
                counters += 1;
            }
        }
        // A row must carry the provider percentage or the complete counter
        // triple; a partial triple never becomes a partial fact.
        if counters != 0 && counters != 3 {
            return Err(invalid());
        }
        if !out.contains_key("percentage") && counters == 0 {
            return Err(invalid());
        }
        if let Some(reset) = row.get("nextResetTime") {
            out.insert(
                "nextResetTime".into(),
                json!(reset.as_u64().ok_or_else(invalid)?),
            );
        }
        rows.push(Value::Object(out));
    }
    Ok(
        json!({"success":true,"code":200,"data":{"level":level,"limits":rows},
        "percent_basis":"consumed","percent_precision":"integer_rounded",
        "counter_unit":"unqualified","reset_encoding":"epoch_milliseconds_unqualified"}),
    )
}
fn normalize_stepfun_usage(body: &Value) -> Result<Value> {
    let invalid = || {
        Error::new(
            "source_format_error",
            "StepFun plan usage representation is unsupported",
        )
    };
    // The payload declares its own contract version; an unexpected version
    // fails closed instead of parsing optimistically.
    if body.get("schema_version").and_then(Value::as_i64) != Some(1) {
        return Err(invalid());
    }
    let scope = plain_str(body.get("scope").ok_or_else(invalid)?, 64).ok_or_else(invalid)?;
    let observed_at_ms = body
        .get("observed_at_ms")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    let plan = body
        .get("plan")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let quota = body
        .get("quota")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    // A known denial is still a fact about the plan: the provider reported the
    // exact counters and why it refuses access. Only an unknown quota state is
    // an observation failure; a missing allowance bit or an allowed read that
    // also names a denial reason is shape drift.
    if quota.get("state").and_then(Value::as_str) != Some("known") {
        return Err(Error::new(
            "observation_failed",
            "Upstream quota state is not known",
        ));
    }
    let allowed = quota
        .get("allowed")
        .and_then(Value::as_bool)
        .ok_or_else(invalid)?;
    let reason = match quota.get("reason") {
        None | Some(Value::Null) => None,
        // Only a denial may carry an empty reason: it has no words and
        // normalizes to absence instead of discarding the whole denial. An
        // allowed read naming any reason — even an empty one — contradicts
        // itself and fails closed in the fallthrough arm below.
        Some(Value::String(text)) if !allowed && text.is_empty() => None,
        Some(value) => Some(plain_str(value, 64).ok_or_else(invalid)?),
    };
    if allowed && reason.is_some() {
        return Err(invalid());
    }
    // Only the empty no-rolling-window condition is qualified; a populated
    // windows array has unqualified semantics and must not pass silently.
    let windows = quota
        .get("windows")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    if !windows.is_empty() {
        return Err(invalid());
    }
    let buckets = quota
        .get("credit_buckets")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty() && rows.len() <= 8)
        .ok_or_else(invalid)?;
    let mut credit_buckets = Vec::with_capacity(buckets.len());
    for bucket in buckets {
        let bucket = bucket.as_object().ok_or_else(invalid)?;
        let kind = plain_str(bucket.get("type").ok_or_else(invalid)?, 32).ok_or_else(invalid)?;
        let total = decimal_str(bucket, "total").ok_or_else(invalid)?;
        let remaining = decimal_str(bucket, "remaining").ok_or_else(invalid)?;
        let mut out = serde_json::Map::new();
        out.insert("type".into(), json!(kind));
        out.insert("total".into(), json!(total));
        out.insert("remaining".into(), json!(remaining));
        for field in ["resets_at_ms", "expires_at_ms"] {
            // A provider-null timestamp is absent evidence, not a zero
            // instant; a non-null value must still be an unsigned epoch.
            match bucket.get(field) {
                None | Some(Value::Null) => {}
                Some(value) => {
                    out.insert(field.into(), json!(value.as_u64().ok_or_else(invalid)?));
                }
            };
        }
        credit_buckets.push(Value::Object(out));
    }
    let mut plan_out = serde_json::Map::new();
    for field in ["state", "family", "name"] {
        if let Some(value) = plan.get(field).and_then(|value| plain_str(value, 128)) {
            plan_out.insert(field.into(), json!(value));
        }
    }
    if let Some(expires) = plan
        .get("subscription")
        .and_then(Value::as_object)
        .and_then(|sub| sub.get("expires_at_ms"))
        .and_then(Value::as_u64)
    {
        plan_out.insert("subscription".into(), json!({"expires_at_ms": expires}));
    }
    if plan_out.is_empty() {
        return Err(invalid());
    }
    let mut quota_out = serde_json::Map::new();
    quota_out.insert("state".into(), json!("known"));
    quota_out.insert("allowed".into(), json!(allowed));
    if let Some(reason) = reason {
        quota_out.insert("reason".into(), json!(reason));
    }
    quota_out.insert("credit_buckets".into(), json!(credit_buckets));
    quota_out.insert("windows".into(), json!([]));
    Ok(
        json!({"schema_version":1,"scope":scope,"observed_at_ms":observed_at_ms,
        "plan":Value::Object(plan_out),
        "quota":Value::Object(quota_out),
        "percent_basis":"counters_exact","identity_fields":"not_retained"}),
    )
}
fn normalize_minimax_remains(body: &Value) -> Result<Value> {
    let invalid = || {
        Error::new(
            "source_format_error",
            "MiniMax plan allowance representation is unsupported",
        )
    };
    let base = body
        .get("base_resp")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    // HTTP 200 carries business errors; base_resp.status_code is the only
    // qualified success signal.
    if base.get("status_code").and_then(Value::as_i64) != Some(0) {
        return Err(Error::new(
            "upstream_rejection",
            "MiniMax plan allowance request was rejected",
        ));
    }
    let remains = body
        .get("model_remains")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty() && rows.len() <= 16)
        .ok_or_else(invalid)?;
    let mut rows = Vec::with_capacity(remains.len());
    let mut seen = std::collections::BTreeSet::new();
    for row in remains {
        let row = row.as_object().ok_or_else(invalid)?;
        let name = plain_str(row.get("model_name").ok_or_else(invalid)?, 64).ok_or_else(invalid)?;
        if !seen.insert(name) {
            return Err(invalid());
        }
        let mut out = serde_json::Map::new();
        out.insert("model_name".into(), json!(name));
        let mut percent = false;
        for field in [
            "current_interval_remaining_percent",
            "current_weekly_remaining_percent",
        ] {
            if let Some(value) = row.get(field) {
                out.insert(field.into(), json!(value.as_u64().ok_or_else(invalid)?));
                percent = true;
            }
        }
        // Count fields carry unpublished units and historically ambiguous
        // semantics; they are not retained. A row without either remaining
        // percent is not a qualified allowance fact.
        if !percent {
            return Err(invalid());
        }
        for field in [
            "current_interval_status",
            "current_weekly_status",
            "start_time",
            "end_time",
            "weekly_start_time",
            "weekly_end_time",
            "remains_time",
        ] {
            if let Some(value) = row.get(field) {
                out.insert(field.into(), json!(value.as_u64().ok_or_else(invalid)?));
            }
        }
        rows.push(Value::Object(out));
    }
    Ok(json!({"base_resp":{"status_code":0},"model_remains":rows,
        "percent_basis":"remaining","counter_fields":"not_retained",
        "status_semantics":"uninterpreted","window_bounds_encoding":"epoch_milliseconds",
        "reset_semantics":"unqualified"}))
}
pub fn dashboard(id: &str) -> &'static str {
    match id {
        "deepseek" => "https://platform.deepseek.com/",
        "opencode-go" => "https://opencode.ai/console",
        "codex-subscription" => "https://chatgpt.com/codex/settings/usage",
        "kimi-code-plan-cn" | "kimi-code-plan-global" => "https://www.kimi.com/code/console",
        "glm-coding-plan" => "https://www.bigmodel.cn/coding-plan/personal/usage",
        "stepfun-token-plan" => "https://platform.stepfun.com",
        "minimax-cn-coding-plan" | "minimax-coding-plan" => {
            "https://platform.minimax.io/console/usage"
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One fixture holds each vendor's response body and the rows the
    /// projection must publish from it, so a change to a vendor's reading
    /// breaks this test rather than silently drifting.
    #[test]
    fn quota_contract_rows_match() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/quota-contract.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        let document: Value = serde_json::from_str(&text).expect("contract fixture is JSON");
        let cases = document["cases"].as_array().expect("cases array");
        assert!(!cases.is_empty(), "the contract has no cases");
        for case in cases {
            let name = case["name"].as_str().expect("case name");
            let source = case["source"].as_str().expect("case source");
            let body = &case["body"];
            let normalized = normalize_observation(source, body)
                .unwrap_or_else(|error| panic!("{name}: normalization failed: {error:?}"));
            let display = quota_display(source, &normalized)
                .unwrap_or_else(|| panic!("{name}: no display projection"));
            assert_eq!(&display["rows"], &case["rows"], "case {name}");
        }
    }
    #[test]
    fn go_quota_denial_requires_exact_provider_status_and_error_type() {
        let go = Provider {
            integration: Some("opencode-go".into()),
            ..Default::default()
        };
        let other = Provider {
            integration: Some("deepseek".into()),
            ..Default::default()
        };
        let body = br#"{"error":{"message":"Go usage limit exceeded","type":"GoUsageLimitError"},"metadata":{"limitName":"monthly","workspace":"secret"},"type":"error"}"#;
        assert_eq!(
            quota_denial(&go, 429, body).unwrap().window.as_deref(),
            Some("monthly")
        );
        assert!(quota_denial(&other, 429, body).is_none());
        assert!(quota_denial(&go, 503, body).is_none());
        assert!(quota_denial(&go, 429, br#"{"error":{"type":"rate_limit_error"}}"#).is_none());
        assert!(quota_denial(&go, 429, br#"{"error":{"type":"CapacityError"}}"#).is_none());
        assert!(quota_denial(&go, 429, &body[..body.len() - 1]).is_none());
        let unknown =
            br#"{"error":{"type":"GoUsageLimitError"},"metadata":{"limitName":"secret"}}"#;
        assert_eq!(quota_denial(&go, 429, unknown).unwrap().window, None);
        let balance = br#"{"error":{"type":"invalid_request_error","message":"Your OpenCode Go limit is used up"},"metadata":{"workspace":"wrk_1","source":"go_balance","action":{"kind":"add_balance"}}}"#;
        assert_eq!(quota_denial(&go, 402, balance).unwrap().window, None);
        assert!(quota_denial(&other, 402, balance).is_none());
        assert!(quota_denial(&go, 400, balance).is_none());
        assert!(
            quota_denial(
                &go,
                402,
                br#"{"error":{"type":"invalid_request_error","message":"Invalid tool arguments"}}"#
            )
            .is_none()
        );
        assert!(
            quota_denial(
                &go,
                402,
                br#"{"error":{"type":"invalid_request_error"},"metadata":{"source":"other"}}"#
            )
            .is_none()
        );
        assert!(quota_denial(&go, 402, br#"{"error":{"type":"GoUsageLimitError"}}"#).is_none());
        assert!(
            quota_denial(
                &go,
                429,
                br#"{"error":{"type":"invalid_request_error"},"metadata":{"source":"go_balance"}}"#
            )
            .is_none()
        );
        assert!(!quota_denial_candidate(&other, 402));
        assert!(quota_denial_candidate(&go, 402));
        assert!(quota_denial_candidate(&go, 429));
        assert!(!quota_denial_candidate(&go, 503));
    }
    #[test]
    fn inference_operations_allow_only_declared_messages_beta_selector() {
        for (path, protocol) in [
            ("/chat/completions", "chat-completions"),
            ("/v1/chat/completions", "chat-completions"),
            ("/responses", "responses"),
            ("/v1/responses", "responses"),
            ("/v1/messages", "messages"),
        ] {
            assert_eq!(inference_protocol("POST", path, None), Some(protocol));
        }
        assert_eq!(
            inference_protocol("POST", "/v1/messages", Some("beta=true")),
            Some("messages")
        );
        for query in [
            "",
            "beta",
            "beta=false",
            "beta=True",
            "beta=true&beta=true",
            "beta=true&beta=false",
            "beta=true&unknown=1",
            "unknown=1",
            "beta=%74rue",
            "b%65ta=true",
        ] {
            assert!(inference_protocol("POST", "/v1/messages", Some(query)).is_none());
        }
        for (method, path, query) in [
            ("GET", "/v1/messages", Some("beta=true")),
            ("POST", "/v1/messages/count_tokens", Some("beta=true")),
            ("POST", "/v1/messages/batches", Some("beta=true")),
            ("POST", "/v1/responses", Some("beta=true")),
            ("POST", "/v1/chat/completions", Some("beta=true")),
            ("GET", "/v1/responses/id", None),
            ("POST", "/v1/responses/id/cancel", None),
        ] {
            assert!(inference_protocol(method, path, query).is_none());
        }
        let declared = inspect("custom").unwrap();
        let messages = declared["endpoint_support"]["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|operation| operation["protocol"] == "messages")
            .unwrap();
        assert_eq!(messages["query_variants"], json!([null, "beta=true"]));
    }

    #[test]
    fn map_and_custom_bases() {
        let p = Provider {
            metadata: Some("deepseek".into()),
            ..Provider::default()
        };
        assert_eq!(
            resolve(&p).unwrap()["messages"],
            "https://api.deepseek.com/anthropic"
        );
        let view = endpoint_view(&p).unwrap();
        assert!(view.get("region").is_none());
        assert_eq!(view["source"], "integration");
        let mut p = Provider {
            integration: Some("custom".into()),
            ..Provider::default()
        };
        p.endpoints
            .insert("chat-completions".into(), "http://127.0.0.1:9000/v1".into());
        assert!(!resolve(&p).unwrap().contains_key("responses"));
        assert_eq!(endpoint_view(&p).unwrap()["source"], "explicit_bases");
        p.endpoints.clear();
        assert!(resolve(&p).is_err());
        p.endpoints
            .insert("unknown".into(), "https://example.com".into());
        assert!(resolve(&p).is_err());
        p.endpoints.clear();
        p.endpoints
            .insert("responses".into(), "http://example.com".into());
        assert!(resolve(&p).is_err());
    }
    #[test]
    fn regional_products_have_fixed_destinations_and_reject_endpoint_overrides() {
        for (id, messages, messages_url, quota, chat) in [
            (
                "kimi-code-plan-cn",
                "https://api.kimi.com/coding/",
                "https://api.kimi.com/coding/v1/messages",
                "https://api.kimi.com/coding/v1/usages",
                Some("https://api.kimi.com/coding/v1"),
            ),
            (
                "kimi-code-plan-global",
                "https://api.kimi.ai/coding/",
                "https://api.kimi.ai/coding/v1/messages",
                "https://api.kimi.ai/coding/v1/usages",
                Some("https://api.kimi.ai/coding/v1"),
            ),
            (
                "minimax-cn-coding-plan",
                "https://api.minimaxi.com/anthropic",
                "https://api.minimaxi.com/anthropic/v1/messages",
                "https://api.minimaxi.com/v1/token_plan/remains",
                None,
            ),
            (
                "minimax-coding-plan",
                "https://api.minimax.io/anthropic",
                "https://api.minimax.io/anthropic/v1/messages",
                "https://api.minimax.io/v1/token_plan/remains",
                None,
            ),
        ] {
            let mut p = Provider {
                integration: Some(id.into()),
                ..Provider::default()
            };
            let endpoints = resolve(&p).unwrap();
            assert_eq!(endpoints["messages"], messages);
            assert_eq!(endpoints.get("chat-completions").map(String::as_str), chat);
            assert_eq!(endpoints.get("responses").map(String::as_str), chat);
            assert_eq!(
                format!(
                    "{}{}",
                    endpoints["messages"].trim_end_matches('/'),
                    operation_path("messages").unwrap()
                ),
                messages_url
            );
            if let Some(base) = chat {
                assert_eq!(
                    format!("{}{}", base, operation_path("responses").unwrap()),
                    format!("{base}/responses")
                );
                assert_eq!(
                    format!("{}{}", base, operation_path("chat-completions").unwrap()),
                    format!("{base}/chat/completions")
                );
            }
            let destination = observation_destination(&p, "quota").unwrap().unwrap();
            assert_eq!(destination.url, quota);
            assert_eq!(destination.auth, AuthStyle::Bearer);
            let view = endpoint_view(&p).unwrap();
            assert!(view.get("region").is_none());
            assert_eq!(view["source"], "integration");
            let declaration = inspect(id).unwrap();
            assert_eq!(declaration["endpoint_setup"], "fixed");
            assert_eq!(
                declaration["endpoint_support"]["endpoints"],
                json!(endpoints)
            );
            let operations = declaration["endpoint_support"]["operations"]
                .as_array()
                .unwrap();
            assert_eq!(operations.len(), endpoints.len() + 1);
            assert!(operations.iter().all(|op| op.get("region").is_none()));
            let quotas: Vec<_> = operations
                .iter()
                .filter(|op| op["purpose"] == "quota")
                .collect();
            assert_eq!(quotas.len(), 1);
            assert_eq!(quotas[0]["url"], quota);
            assert_eq!(
                quotas[0]["path_template"],
                if chat.is_some() {
                    "/usages"
                } else {
                    "/v1/token_plan/remains"
                }
            );
            if chat.is_some() {
                assert_eq!(
                    declaration["authentication_methods"],
                    json!(["api-key", "login"])
                );
                assert_eq!(declaration["login_sources"], json!(["omp"]));
            }
            for base in [messages, "https://example.com", "not a URL"] {
                p.endpoints.insert("messages".into(), base.into());
                assert_eq!(resolve(&p).unwrap_err().field.as_deref(), Some("endpoints"));
                assert!(endpoint_view(&p).is_err());
                assert!(observation_destination(&p, "quota").is_err());
                p.endpoints.clear();
            }
        }
        let singleton = Provider {
            metadata: Some("deepseek".into()),
            endpoints: map(&[("messages", "https://api.deepseek.com/anthropic")]),
            ..Provider::default()
        };
        assert!(resolve(&singleton).is_err());
    }

    #[test]
    fn regional_metadata_is_exact_and_legacy_integration_ids_are_rejected() {
        for id in [
            "kimi-code-plan-cn",
            "kimi-code-plan-global",
            "minimax-cn-coding-plan",
            "minimax-coding-plan",
        ] {
            let p = Provider {
                metadata: Some(id.into()),
                ..Provider::default()
            };
            assert_eq!(integration_id(&p).unwrap(), id);
            assert_eq!(resolve(&p).unwrap(), fixed_endpoints(id).unwrap());
        }
        for id in ["kimi-for-coding", "kimi-code"] {
            let mut p = Provider {
                metadata: Some(id.into()),
                ..Provider::default()
            };
            assert!(integration_id(&p).is_err());
            p.integration = Some("kimi-code-plan-global".into());
            assert_eq!(integration_id(&p).unwrap(), "kimi-code-plan-global");
            assert_eq!(p.metadata.as_deref(), Some(id));
        }
        for id in ["kimi-coding-plan", "minimax-m-plan"] {
            assert!(fixed_endpoints(id).is_err());
            assert!(inspect(id).is_err());
            let p = Provider {
                integration: Some(id.into()),
                ..Provider::default()
            };
            assert!(integration_id(&p).is_err());
        }
    }
    #[tokio::test]
    async fn socks_proxy_resolves_host_remotely_and_does_not_fall_back_directly() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_address = proxy.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = proxy.accept().await.unwrap();
            let mut greeting = [0; 2];
            socket.read_exact(&mut greeting).await.unwrap();
            assert_eq!(greeting[0], 5);
            let mut methods = vec![0; greeting[1] as usize];
            socket.read_exact(&mut methods).await.unwrap();
            assert!(methods.contains(&0));
            socket.write_all(&[5, 0]).await.unwrap();
            let mut request = [0; 4];
            socket.read_exact(&mut request).await.unwrap();
            assert_eq!(request, [5, 1, 0, 3]);
            let length = socket.read_u8().await.unwrap();
            let mut host = vec![0; length as usize];
            socket.read_exact(&mut host).await.unwrap();
            let port = socket.read_u16().await.unwrap();
            socket
                .write_all(&[5, 1, 0, 1, 0, 0, 0, 0, 0, 0])
                .await
                .unwrap();
            (host, port)
        });
        let config = Config {
            network: Some(crate::config::Network {
                proxy_url: format!("socks5://{proxy_address}"),
            }),
            ..Config::empty()
        };
        let result = tokio::time::timeout(
            Duration::from_secs(5),
            client(&config)
                .unwrap()
                .get("http://proxy-test.invalid:4321/")
                .send(),
        )
        .await
        .unwrap();
        assert!(result.is_err());
        let (host, port) = server.await.unwrap();
        assert_eq!(host.as_slice(), b"proxy-test.invalid");
        assert_eq!(port, 4321);

        let destination = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let destination_address = destination.local_addr().unwrap();
        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_address = proxy.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (socket, _) = proxy.accept().await.unwrap();
            drop(socket);
        });
        let config = Config {
            network: Some(crate::config::Network {
                proxy_url: format!("socks5://{proxy_address}"),
            }),
            ..Config::empty()
        };
        let result = tokio::time::timeout(
            Duration::from_secs(5),
            client(&config)
                .unwrap()
                .get(format!("http://{destination_address}/"))
                .send(),
        )
        .await
        .unwrap();
        assert!(result.is_err());
        server.await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(100), destination.accept())
                .await
                .is_err()
        );
    }
    fn go_usage_body() -> Value {
        json!({"usage":{
            "rolling":{"status":"ok","percent":0,"resetsAt":"2026-10-23T19:04:44.687Z"},
            "weekly":{"status":"ok","percent":0,"resetsAt":"2026-10-26T00:00:00.000Z"},
            "monthly":{"status":"ok","percent":62,"resetsAt":"2026-11-09T03:13:27.000Z"}
        }})
    }
    #[test]
    fn go_quota_access_projects_all_windows_and_current_states() {
        let mut body = go_usage_body();
        body["usage"]["rolling"]["percent"] = json!(999);
        body["usage"]["weekly"]["status"] = json!("rate-limited");
        let normalized = normalize_observation("go_usage_api", &body).unwrap();
        assert_eq!(
            quota_access("go_usage_api", &normalized),
            Some(QuotaAccess {
                coverage: None,
                windows: vec![
                    QuotaAccessWindow {
                        window: "rolling".into(),
                        access_state: "available",
                        reset_at: "2026-10-23T19:04:44.687Z".into(),
                    },
                    QuotaAccessWindow {
                        window: "weekly".into(),
                        access_state: "rate-limited",
                        reset_at: "2026-10-26T00:00:00.000Z".into(),
                    },
                    QuotaAccessWindow {
                        window: "monthly".into(),
                        access_state: "available",
                        reset_at: "2026-11-09T03:13:27.000Z".into(),
                    },
                ],
            })
        );
    }

    #[test]
    fn go_quota_access_rejects_missing_or_malformed_windows() {
        let valid = go_usage_body();
        let mut cases = vec![
            Value::Null,
            json!({}),
            json!({"usage": null}),
            json!({"usage": []}),
        ];
        for name in ["rolling", "weekly", "monthly"] {
            let mut missing_window = valid.clone();
            missing_window["usage"]
                .as_object_mut()
                .unwrap()
                .remove(name);
            cases.push(missing_window);
            let mut invalid_window = valid.clone();
            invalid_window["usage"][name] = json!([]);
            cases.push(invalid_window);
            for field in ["status", "resetsAt"] {
                let mut missing_field = valid.clone();
                missing_field["usage"][name]
                    .as_object_mut()
                    .unwrap()
                    .remove(field);
                cases.push(missing_field);
                for value in [Value::Null, json!(42), json!("")] {
                    let mut invalid_field = valid.clone();
                    invalid_field["usage"][name][field] = value;
                    cases.push(invalid_field);
                }
            }
            for status in ["unknown", "exhausted", "available"] {
                let mut unknown_status = valid.clone();
                unknown_status["usage"][name]["status"] = json!(status);
                cases.push(unknown_status);
            }
        }
        for data in cases {
            assert_eq!(quota_access("go_usage_api", &data), None, "{data}");
        }
    }

    #[test]
    fn quota_access_rejects_non_go_sources() {
        let data = go_usage_body();
        for source in [
            "",
            "official_models_api",
            "kimi_usage_api",
            "glm_monitor_api",
            "minimax_plan_remains_api",
            "stepfun_usage_api",
            "unknown",
        ] {
            assert_eq!(quota_access(source, &data), None, "{source}");
        }
    }

    fn balance_body(available: bool) -> Value {
        json!({"is_available":available,"balance_infos":[
            {"currency":"USD","total_balance":"0001.2000","granted_balance":"0.2000","topped_up_balance":"1.0000"},
            {"currency":"CNY","total_balance":"2.000","granted_balance":"0.000","topped_up_balance":"2.000"}]})
    }

    #[test]
    fn balance_quota_access_projects_normalized_availability_per_currency() {
        for (available, state) in [(true, "available"), (false, "unavailable")] {
            let normalized =
                normalize_observation("official_balance_api", &balance_body(available)).unwrap();
            assert_eq!(
                quota_access("official_balance_api", &normalized),
                Some(QuotaAccess {
                    coverage: None,
                    windows: vec![
                        QuotaAccessWindow {
                            window: "balance-USD".into(),
                            access_state: state,
                            reset_at: String::new(),
                        },
                        QuotaAccessWindow {
                            window: "balance-CNY".into(),
                            access_state: state,
                            reset_at: String::new(),
                        },
                    ],
                })
            );
        }
        // A fact without a normalized availability value qualifies no access.
        assert_eq!(quota_access("official_balance_api", &json!({})), None);
        assert_eq!(
            quota_access(
                "official_balance_api",
                &json!({"is_available":"yes","balance_infos":[]})
            ),
            None
        );
    }

    #[test]
    fn balance_display_projects_remaining_credit_rows_per_currency() {
        let normalized =
            normalize_observation("official_balance_api", &balance_body(true)).unwrap();
        let display = balance_display("official_balance_api", &normalized).unwrap();
        let rows = display["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["label"]["key"], "balance-USD");
        assert_eq!(rows[0]["basis"], "credit");
        assert!(rows[0]["percent"].is_null());
        // Exact decimal strings are retained verbatim; no sum or conversion.
        assert_eq!(
            rows[0]["counters"],
            json!({"currency":"USD","total_balance":"0001.2000","granted_balance":"0.2000","topped_up_balance":"1.0000"})
        );
        assert_eq!(rows[0]["unit"], "USD");
        assert_eq!(rows[0]["reset"], json!({"kind":"none"}));
        assert_eq!(rows[1]["label"]["key"], "balance-CNY");
        assert_eq!(rows[1]["counters"]["currency"], "CNY");
        assert_eq!(rows[1]["unit"], "CNY");
        assert_eq!(display["plan"], Value::Null);
        // Balance and discovery are not subscription quota displays.
        assert!(quota_display("official_balance_api", &normalized).is_none());
        assert!(balance_display("official_models_api", &normalized).is_none());
        assert!(balance_display("go_usage_api", &normalized).is_none());
    }

    #[test]
    fn go_quota_declares_exact_separate_read_without_rule_inputs() {
        let provider = Provider {
            integration: Some("opencode-go".into()),
            ..Default::default()
        };
        let quota = observation_destination(&provider, "quota")
            .unwrap()
            .unwrap();
        assert_eq!(quota.url, "https://opencode.ai/zen/go/v1/usage");
        assert_ne!(
            quota.url,
            observation_destination(&provider, "models")
                .unwrap()
                .unwrap()
                .url
        );
        let declaration = inspect("opencode-go").unwrap();
        let operation = declaration["endpoint_support"]["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["purpose"] == "quota")
            .unwrap();
        assert_eq!(operation["method"], "GET");
        assert_eq!(operation["url"], quota.url);
        assert_eq!(operation["path_template"], "/zen/go/v1/usage");
        assert_eq!(declaration["provider_input_capabilities"], json!([]));
    }
    #[test]
    fn go_usage_retains_only_qualified_consumed_windows_and_exact_reset_announcements() {
        let mut body = go_usage_body();
        body["workspace"] = json!("must-not-retain");
        body["usage"]["monthly"]["remaining"] = json!(38);
        body["usage"]["other"] = json!({"identity":"must-not-retain"});
        let normalized = normalize_observation("go_usage_api", &body).unwrap();
        assert_eq!(normalized["usage"], go_usage_body()["usage"]);
        assert_eq!(normalized["percent_basis"], "consumed");
        assert_eq!(normalized["percent_precision"], "floored");
        assert_eq!(normalized["reset_basis"], "announcement");
        assert_eq!(normalized.as_object().unwrap().len(), 4);
        assert_eq!(
            normalize_observation("go_usage_api", &normalized).unwrap(),
            normalized
        );
        // There is no published current maximum: do not clamp an overage.
        body["usage"]["monthly"]["percent"] = json!(101);
        assert_eq!(
            normalize_observation("go_usage_api", &body).unwrap()["usage"]["monthly"]["percent"],
            101
        );
    }
    #[test]
    fn go_usage_accepts_rate_limited_as_a_current_consumed_window() {
        let mut body = go_usage_body();
        body["usage"]["monthly"]["status"] = json!("rate-limited");
        body["usage"]["monthly"]["percent"] = json!(100);
        let normalized = normalize_observation("go_usage_api", &body).unwrap();
        assert_eq!(normalized["usage"]["monthly"]["status"], "rate-limited");
        assert_eq!(normalized["usage"]["monthly"]["percent"], 100);
        let display = quota_display("go_usage_api", &normalized).unwrap();
        assert_eq!(display["rows"][2]["status"], "rate-limited");
        assert_eq!(display["rows"][2]["percent"], 100);
    }
    #[test]
    fn malformed_or_unqualified_go_window_never_becomes_zero_or_partial_success() {
        let valid = go_usage_body();
        let mut cases = vec![
            Value::Null,
            json!({}),
            json!({"usage":[]}),
            json!({"rollingUsage":{"status":"ok","usagePercent":0,"resetInSec":3600}}),
        ];
        for name in ["rolling", "weekly", "monthly"] {
            for field in ["status", "percent", "resetsAt"] {
                let mut body = valid.clone();
                body["usage"][name].as_object_mut().unwrap().remove(field);
                cases.push(body);
            }
            for percent in [json!(-1), json!(0.5), json!("0"), json!(null), json!(true)] {
                let mut body = valid.clone();
                body["usage"][name]["percent"] = percent;
                cases.push(body);
            }
            for status in ["unknown", "", "ok\n", "rate_limited"] {
                let mut body = valid.clone();
                body["usage"][name]["status"] = json!(status);
                cases.push(body);
            }
            for reset in [
                "2026-02-30T00:00:00Z",
                "2026-10-23T00:00:00+00:00",
                "2026-10-23",
                "2026-10-23T00:00:00Z\n",
            ] {
                let mut body = valid.clone();
                body["usage"][name]["resetsAt"] = json!(reset);
                cases.push(body);
            }
            let mut body = valid.clone();
            body["usage"][name]["resetsAt"] =
                json!(format!("2026-10-23T00:00:00.{}Z", "0".repeat(80)));
            cases.push(body);
        }
        for body in cases {
            assert_eq!(
                normalize_observation("go_usage_api", &body)
                    .unwrap_err()
                    .code,
                "source_format_error"
            );
        }
    }
    #[tokio::test]
    async fn go_usage_transport_sends_truthful_read_headers_and_bounds_untrusted_responses() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = tempfile::tempdir().unwrap();
        let store = crate::storage::Store::at(dir.path().into());
        let owner = crate::secrets::owner_tag(&store, "provider", "go-test").unwrap();
        let key_ref = crate::secrets::put(&store, &owner, b"synthetic-test-key").unwrap();
        let provider = Provider {
            integration: Some("opencode-go".into()),
            auth: Some(crate::config::Auth::ApiKey { key_ref }),
            ..Default::default()
        };
        let mut oversized = go_usage_body();
        oversized["ignored"] = json!("x".repeat(64 * 1024));
        for (status, body, expected) in [
            (200, go_usage_body().to_string(), None),
            (200, oversized.to_string(), Some("source_format_error")),
            (
                403,
                "private provider error must not escape".into(),
                Some("upstream_rejection"),
            ),
            (302, String::new(), Some("upstream_rejection")),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let count = socket.read(&mut chunk).await.unwrap();
                    assert!(count > 0 && request.len() + count <= 8192);
                    request.extend_from_slice(&chunk[..count]);
                }
                let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
                assert!(request.starts_with("get /zen/go/v1/usage http/1.1\r\n"));
                assert!(request.contains(concat!(
                    "\r\nuser-agent: tmax/",
                    env!("CARGO_PKG_VERSION"),
                    "\r\n"
                )));
                assert!(request.contains("\r\naccept: application/json\r\n"));
                assert!(request.contains("\r\nauthorization: bearer synthetic-test-key\r\n"));
                for header in ["x-opencode-", "x-session-id:", "x-tmax-", "session_id:"] {
                    assert!(!request.contains(header));
                }
                let response = format!(
                    "HTTP/1.1 {status} fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nLocation: /must-not-follow\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                // An oversized-response reader may close as soon as its bound
                // is reached; the fixture need not finish writing those bytes.
                let _ = socket.write_all(response.as_bytes()).await;
            });
            let url = format!("http://{address}/zen/go/v1/usage");
            let destination = ObservationDestination {
                url: &url,
                ..GO_USAGE_DESTINATION
            };
            let result =
                acquire_observation(&store, &Config::empty(), &provider, destination).await;
            tokio::time::timeout(Duration::from_secs(5), server)
                .await
                .unwrap()
                .unwrap();
            match expected {
                Some(code) => assert_eq!(result.err().unwrap().code, code),
                None => {
                    let acquired = result.unwrap();
                    assert_eq!(acquired.status, 200);
                    assert_eq!(acquired.data["usage"], go_usage_body()["usage"]);
                }
            }
        }
    }
    #[test]
    fn model_discovery_preserves_exact_ids_and_rejects_invalid_or_excessive_records() {
        let source = DEEPSEEK_MODELS_DESTINATION.source;
        let exact = "模型/Exact-ID ";
        let longest = "m".repeat(512);
        let normalized = normalize_observation(
            source,
            &json!({"data":[{"id":exact,"owned_by":"not-an-account-identity","protocol":"responses"},{"id":longest}]}),
        )
        .unwrap();
        assert_eq!(
            normalized,
            json!({"models":[exact,longest],"registered_models":[],"registration":"not_performed"})
        );
        assert_eq!(
            normalize_observation(source, &json!({"data":[]})).unwrap()["models"],
            json!([])
        );
        let mut records = vec![json!({"id":"model"}); 10000];
        assert_eq!(
            normalize_observation(source, &json!({"data":records})).unwrap()["models"]
                .as_array()
                .unwrap()
                .len(),
            10000
        );
        records.push(json!({"id":"one-too-many"}));
        let mut malformed = vec![
            Value::Null,
            json!({}),
            json!({"data":{}}),
            json!({"data":records}),
        ];
        for id in [
            json!(""),
            json!("m".repeat(513)),
            json!("模型".repeat(171)),
            json!("model\n"),
            json!("model\u{007f}"),
            json!(null),
            json!(42),
        ] {
            // One valid record must not turn a malformed list into partial success.
            malformed.push(json!({"data":[{"id":"valid"},{"id":id}]}));
        }
        malformed.push(json!({"data":[{"id":"valid"},{}]}));
        for body in malformed {
            assert_eq!(
                normalize_observation(source, &body).unwrap_err().code,
                "source_format_error"
            );
        }
    }

    #[tokio::test]
    async fn deepseek_models_transport_authenticates_and_bounds_untrusted_discovery() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = tempfile::tempdir().unwrap();
        let store = crate::storage::Store::at(dir.path().into());
        let owner = crate::secrets::owner_tag(&store, "provider", "deepseek-test").unwrap();
        let key_ref = crate::secrets::put(&store, &owner, b"synthetic-deepseek-key").unwrap();
        let provider = Provider {
            integration: Some("deepseek".into()),
            auth: Some(crate::config::Auth::ApiKey { key_ref }),
            ..Default::default()
        };
        let destination = observation_destination(&provider, "models")
            .unwrap()
            .unwrap();
        assert_eq!(destination.url, "https://api.deepseek.com/models");
        assert_eq!(destination.contract, "deepseek_models_v1");
        let valid = json!({"data":[{"id":"deepseek-flash","owned_by":"must-not-retain"}]});
        let mut oversized = valid.clone();
        oversized["ignored"] = json!("x".repeat(4 * 1024 * 1024));
        for (status, body, expected) in [
            (200, valid.to_string(), None),
            (200, oversized.to_string(), Some("source_format_error")),
            (200, "not JSON".into(), Some("source_format_error")),
            (
                200,
                json!({"data":[{"id":""}]}).to_string(),
                Some("source_format_error"),
            ),
            (401, "private rejection".into(), Some("upstream_rejection")),
            (429, "private limit".into(), Some("upstream_rejection")),
            (302, String::new(), Some("upstream_rejection")),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let count = socket.read(&mut chunk).await.unwrap();
                    assert!(count > 0 && request.len() + count <= 8192);
                    request.extend_from_slice(&chunk[..count]);
                }
                let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
                assert!(request.starts_with("get /models http/1.1\r\n"));
                assert!(request.contains("\r\nauthorization: bearer synthetic-deepseek-key\r\n"));
                assert!(request.contains("\r\naccept: application/json\r\n"));
                let response = format!(
                    "HTTP/1.1 {status} fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nLocation: /must-not-follow\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
            let url = format!("http://{address}/models");
            let result = acquire_observation(
                &store,
                &Config::empty(),
                &provider,
                ObservationDestination {
                    url: &url,
                    ..destination
                },
            )
            .await;
            tokio::time::timeout(Duration::from_secs(5), server)
                .await
                .unwrap()
                .unwrap();
            match expected {
                Some(code) => {
                    let error = result.err().unwrap();
                    assert_eq!(error.code, code);
                    assert!(!error.to_string().contains("private"));
                }
                None => {
                    let acquired = result.unwrap();
                    assert_eq!(acquired.status, 200);
                    assert_eq!(
                        acquired.data,
                        json!({"models":["deepseek-flash"],"registered_models":[],"registration":"not_performed"})
                    );
                }
            }
        }
    }

    #[test]
    fn new_integrations_resolve_declared_maps() {
        let glm = Provider {
            integration: Some("glm-coding-plan".into()),
            ..Default::default()
        };
        let bases = resolve(&glm).unwrap();
        assert_eq!(bases["messages"], "https://open.bigmodel.cn/api/anthropic");
        assert_eq!(bases["responses"], "https://open.bigmodel.cn/api/v1");
        assert_eq!(bases.len(), 3);
        let stepfun = Provider {
            integration: Some("stepfun-token-plan".into()),
            ..Default::default()
        };
        let bases = resolve(&stepfun).unwrap();
        assert_eq!(
            bases["chat-completions"],
            "https://api.stepfun.com/step_plan/v1"
        );
        assert_eq!(bases["messages"], "https://api.stepfun.com/step_plan");
        assert_eq!(bases["responses"], "https://api.stepfun.com/step_plan/v1");
        assert_eq!(bases.len(), 3);
        let declaration = inspect("stepfun-token-plan").unwrap();
        assert_eq!(
            declaration["protocols"],
            json!(["chat-completions", "messages", "responses"])
        );
        assert!(
            declaration["endpoint_support"]["operations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|operation| {
                    operation["protocol"] == "responses"
                        && operation["path_template"] == "/responses"
                        && operation["streaming"] == "sse"
                })
        );
        assert!(
            declaration["restrictions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|restriction| restriction
                    .as_str()
                    .unwrap()
                    .contains("deepseek-v4.1-flash"))
        );
        assert_eq!(
            integration_id(&Provider {
                metadata: Some("stepfun-step-plan".into()),
                ..Default::default()
            })
            .unwrap(),
            "stepfun-token-plan"
        );
    }

    #[test]
    fn quota_display_projects_windows_bases_and_reset_evidence_per_source() {
        let go = normalize_observation("go_usage_api", &go_usage_body()).unwrap();
        let display = quota_display("go_usage_api", &go).unwrap();
        let rows = display["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["label"]["key"], "rolling");
        assert_eq!(rows[0]["basis"], "consumed_percent");
        assert_eq!(rows[0]["reset"]["kind"], "announced");
        assert_eq!(rows[2]["label"]["key"], "monthly");
        assert_eq!(rows[2]["percent"], 62);
        assert_eq!(rows[2]["status"], "ok");
        assert_eq!(display["notes"], json!(["percent_consumed_floored"]));

        let kimi = normalize_observation(
            "kimi_usage_api",
            &json!({
                "usage":{"limit":"100","used":"9","remaining":"91","resetTime":"2026-11-06T15:42:16.495050Z"},
                "limits":[{"window":{"duration":300,"timeUnit":"TIME_UNIT_MINUTE"},
                    "detail":{"limit":"100","remaining":"100","resetTime":"2026-11-06T08:42:16.495050Z"}}]
            }),
        )
        .unwrap();
        let display = quota_display("kimi_usage_api", &kimi).unwrap();
        let rows = display["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        // Exact decimal strings are preserved; no counter is calculated.
        assert_eq!(
            rows[0]["counters"],
            json!({"limit":"100","used":"9","remaining":"91"})
        );
        assert_eq!(rows[0]["reset"]["kind"], "provider_timestamp");
        assert_eq!(rows[1]["label"]["duration"], 300);
        assert_eq!(
            display["notes"],
            json!(["counters_unit_unqualified", "usage_and_limits_may_overlap"])
        );

        let glm = normalize_observation(
            "glm_monitor_api",
            &json!({"success":true,"code":200,"data":{"level":"max","limits":[
                {"type":"TOKENS_LIMIT","unit":3,"number":5,"percentage":0},
                {"type":"TOKENS_LIMIT","unit":6,"number":1,"percentage":0,"nextResetTime":1794371479999_u64},
                {"type":"TIME_LIMIT","unit":5,"number":1,"usage":4000,"currentValue":0,"remaining":4000,"nextResetTime":1795231968999_u64}
            ]}}),
        )
        .unwrap();
        let display = quota_display("glm_monitor_api", &glm).unwrap();
        let rows = display["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["label"]["unit"], 3);
        assert_eq!(rows[0]["reset"]["kind"], "absent");
        assert_eq!(rows[1]["reset"]["kind"], "unqualified_epoch_millis");
        assert_eq!(rows[1]["reset"]["raw"], json!(1794371479999_u64));
        // An unqualified encoding is never converted here.
        assert!(rows[1]["reset"].get("at").is_none());
        assert_eq!(rows[2]["basis"], "counters");
        assert_eq!(rows[2]["counters"]["remaining"], 4000);
        assert_eq!(display["plan"], json!({"level":"max"}));

        let minimax = normalize_observation(
            "minimax_plan_remains_api",
            &json!({"base_resp":{"status_code":0},"model_remains":[
                {"model_name":"general","current_interval_remaining_percent":100,"current_interval_status":1,
                 "end_time":1793959200000_u64,"current_weekly_remaining_percent":100,"current_weekly_status":3,
                 "weekly_end_time":1794182400000_u64},
                {"model_name":"video","current_interval_remaining_percent":100,"current_interval_status":3,
                 "current_weekly_remaining_percent":100,"current_weekly_status":3,"weekly_end_time":1794182400000_u64}
            ]}),
        )
        .unwrap();
        let rows = quota_display("minimax_plan_remains_api", &minimax).unwrap()["rows"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["label"]["window"], "interval");
        assert_eq!(rows[1]["label"]["window"], "weekly");
        assert_eq!(rows[1]["basis"], "remaining_percent");
        // Video is weekly-only: its interval percent is not shown as a window.
        assert_eq!(rows[2]["label"]["name"], "video");
        assert_eq!(rows[2]["label"]["window"], "weekly");
        assert_eq!(rows[2]["status"], 3);
        assert_eq!(rows[2]["reset"]["raw"], json!(1794182400000_u64));

        let stepfun = normalize_observation(
            "stepfun_usage_api",
            &json!({"schema_version":1,"scope":"personal_account","observed_at_ms":1793945261957_u64,
                "plan":{"state":"known","family":"token","name":"Token-Pro",
                    "subscription":{"expires_at_ms":1804143379000_u64}},
                "quota":{"state":"known","allowed":true,"windows":[],
                    "credit_buckets":[{"type":"subscription","total":"8000000000","remaining":"7564747788",
                        "resets_at_ms":1795073471000_u64,"expires_at_ms":1804143379000_u64}]}}),
        )
        .unwrap();
        let display = quota_display("stepfun_usage_api", &stepfun).unwrap();
        let rows = display["rows"].as_array().unwrap();
        assert_eq!(rows[0]["basis"], "credit");
        assert_eq!(
            rows[0]["counters"],
            json!({"remaining":"7564747788","total":"8000000000"})
        );
        assert_eq!(rows[0]["reset"]["kind"], "window_end");
        assert_eq!(rows[0]["expiry"]["raw"], json!(1804143379000_u64));
        assert_eq!(display["plan"]["name"], "Token-Pro");
        assert_eq!(display["plan"]["expires_at_ms"], json!(1804143379000_u64));
        // A provider-null timestamp is absence: no reset or expiry is shown.
        let null_reset = normalize_observation(
            "stepfun_usage_api",
            &json!({"schema_version":1,"scope":"personal_account","observed_at_ms":1793945261957_u64,
                "plan":{"state":"known","family":"token","name":"Token-Pro"},
                "quota":{"state":"known","allowed":false,"reason":"quota_exceeded","windows":[],
                    "credit_buckets":[{"type":"subscription","total":"20000000000","remaining":"0",
                        "resets_at_ms":null,"expires_at_ms":null}]}}),
        )
        .unwrap();
        let rows = quota_display("stepfun_usage_api", &null_reset).unwrap()["rows"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(
            rows[0]["counters"],
            json!({"remaining":"0","total":"20000000000"})
        );
        assert_eq!(rows[0]["reset"]["kind"], "absent");
        assert!(rows[0].get("expiry").is_none());

        let denied = normalize_observation(
            "stepfun_usage_api",
            &json!({"schema_version":1,"scope":"personal_account","observed_at_ms":1796801526352_u64,
                "plan":{"state":"known","family":"token","name":"Token-Max",
                    "subscription":{"expires_at_ms":1804045780000_u64}},
                "quota":{"state":"known","allowed":false,"reason":"quota_exceeded","windows":[],
                    "credit_buckets":[{"type":"subscription","total":"20000000000","remaining":"0",
                        "resets_at_ms":1798861780000_u64,"expires_at_ms":1804045780000_u64}]}}),
        )
        .unwrap();
        let display = quota_display("stepfun_usage_api", &denied).unwrap();
        assert_eq!(
            display["rows"][0]["counters"],
            json!({"remaining":"0","total":"20000000000"})
        );

        // Balance and discovery sources are not subscription quota reports.
        assert!(quota_display("official_balance_api", &json!({})).is_none());
        assert!(quota_display("official_models_api", &json!({})).is_none());
    }
    #[test]
    fn quota_destinations_declare_auth_style() {
        let glm = Provider {
            integration: Some("glm-coding-plan".into()),
            ..Default::default()
        };
        let glm_quota = observation_destination(&glm, "quota").unwrap().unwrap();
        assert_eq!(
            glm_quota.url,
            "https://open.bigmodel.cn/api/monitor/usage/quota/limit"
        );
        assert_eq!(glm_quota.auth, AuthStyle::RawKey);
        assert!(observation_destination(&glm, "auth").unwrap().is_none());
        let stepfun = Provider {
            integration: Some("stepfun-token-plan".into()),
            ..Default::default()
        };
        let stepfun_quota = observation_destination(&stepfun, "quota").unwrap().unwrap();
        assert_eq!(
            stepfun_quota.url,
            "https://api.stepfun.com/step_plan/v1/usage"
        );
        assert_eq!(stepfun_quota.auth, AuthStyle::Bearer);
        for id in [
            "kimi-code-plan-cn",
            "kimi-code-plan-global",
            "glm-coding-plan",
            "stepfun-token-plan",
            "minimax-cn-coding-plan",
            "minimax-coding-plan",
        ] {
            let declaration = inspect(id).unwrap();
            assert_eq!(declaration["provider_input_capabilities"], json!([]));
            assert!(
                declaration["endpoint_support"]["operations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|op| op["purpose"] == "quota"
                        && op["method"] == "GET"
                        && op.get("authorization").is_some()),
                "{id} must declare its quota operation with an authorization style"
            );
        }
    }

    fn kimi_usage_body() -> Value {
        json!({
            "usage": {"limit":"100","used":"20","remaining":"80","resetTime":"2026-10-29T15:42:16.495050Z"},
            "limits": [
                {"window":{"duration":300,"timeUnit":"TIME_UNIT_MINUTE"},
                 "detail":{"limit":"100","remaining":"100","resetTime":"2026-10-28T04:42:16.495050Z"}}
            ],
            "usages": {"limit_5h":{"used_ratio":0.4341,"reset_time":"2026-10-27T18:42:15Z"}},
            "booster_wallet": {"status":"STATUS_DISABLED","userId":"must-not-retain"}
        })
    }
    #[test]
    fn kimi_usage_keeps_reported_counters_and_drops_unqualified_or_identity_fields() {
        let normalized = normalize_observation("kimi_usage_api", &kimi_usage_body()).unwrap();
        assert_eq!(normalized["usage"]["remaining"], json!("80"));
        assert_eq!(
            normalized["usage"]["resetTime"],
            json!("2026-10-29T15:42:16.495050Z")
        );
        assert_eq!(normalized["limits"][0]["window"]["duration"], json!(300));
        assert_eq!(
            normalized["limits"][0]["window"]["timeUnit"],
            json!("TIME_UNIT_MINUTE")
        );
        assert_eq!(normalized["limits"][0]["detail"]["remaining"], json!("100"));
        assert!(normalized["limits"][0]["detail"].get("used").is_none());
        assert_eq!(normalized["counter_unit"], json!("unqualified"));
        assert!(normalized.get("usages").is_none());
        assert!(normalized.get("booster_wallet").is_none());
        assert_eq!(
            normalize_observation("kimi_usage_api", &normalized).unwrap(),
            normalized
        );
    }

    #[test]
    fn kimi_partial_counters_remain_unknown_instead_of_becoming_zero() {
        for usage in [
            json!({"limit":"100","used":"100"}),
            json!({"limit":"100","used":"28"}),
            json!({"used":"0"}),
            json!({"remaining":"0"}),
            json!({"remaining":"9007199254740993.000000000000000001"}),
        ] {
            let mut reported = usage.clone();
            reported["resetTime"] = json!("not-a-timestamp");
            let normalized = normalize_kimi_usage(&json!({"usage":reported})).unwrap();
            assert_eq!(normalized["usage"], usage);
            assert_eq!(normalized["limits"], json!([]));
            assert_eq!(normalize_kimi_usage(&normalized).unwrap(), normalized);
        }
        let normalized = normalize_kimi_usage(&json!({
            "usage": {"limit":"-1","used":null,"remaining":"72",
                "resetTime":"2026-10-29T23:42:16+08:00"},
            "limits": "unrecognized"
        }))
        .unwrap();
        assert_eq!(
            normalized["usage"],
            json!({
                "remaining":"72","resetTime":"2026-10-29T23:42:16+08:00"
            })
        );
    }

    #[test]
    fn kimi_windows_survive_bad_neighbors_and_incomplete_descriptions() {
        let normalized = normalize_kimi_usage(&json!({
            "usage": false,
            "limits": [
                null,
                {"detail":{"limit":"bad","used":null}},
                {"window":{"duration":0.5,"timeUnit":"TIME_UNIT_MINUTE"},
                 "detail":{"limit":"-1","remaining":"0","resetTime":"invalid"}},
                {"window":{"duration":300},"detail":{"used":"43"}},
                {"window":{"duration":300},"detail":{"remaining":"57"}}
            ]
        }))
        .unwrap();
        assert_eq!(normalized["usage"], json!({}));
        assert_eq!(
            normalized["limits"],
            json!([
                {"window":{"timeUnit":"TIME_UNIT_MINUTE"},"detail":{"remaining":"0"}},
                {"window":{"duration":300},"detail":{"used":"43"}},
                {"window":{"duration":300},"detail":{"remaining":"57"}}
            ])
        );
        assert_eq!(normalize_kimi_usage(&normalized).unwrap(), normalized);

        let windows: Vec<_> = (1..=12)
            .map(|duration| {
                json!({
                    "window":{"duration":duration,"timeUnit":"TIME_UNIT_MINUTE"},
                    "detail":{"used":duration.to_string()}
                })
            })
            .collect();
        let normalized = normalize_kimi_usage(&json!({"limits":windows})).unwrap();
        assert_eq!(normalized["limits"], json!(windows));
    }

    #[test]
    fn kimi_rejects_responses_without_any_recognizable_allowance() {
        for body in [
            Value::Null,
            json!({"booster_wallet":{"remaining":"100"}}),
            json!({"usage":{"resetTime":"2026-10-29T15:42:16Z"}}),
            json!({"usage":{"limit":"-1","used":null,"remaining":"bad"},
                "limits":[null,{"detail":{"remaining":false}}]}),
        ] {
            assert_eq!(
                normalize_kimi_usage(&body).unwrap_err().code,
                "source_format_error"
            );
        }
    }

    fn glm_monitor_body() -> Value {
        json!({"code":200,"success":true,"msg":"ok","data":{"level":"max","limits":[
            {"type":"TOKENS_LIMIT","unit":3,"number":5,"percentage":17,"nextResetTime":1793128801192u64},
            {"type":"TOKENS_LIMIT","unit":6,"number":1,"percentage":24,"nextResetTime":1793161879984u64},
            {"type":"TIME_LIMIT","unit":5,"number":1,"usage":4000,"currentValue":0,"remaining":4000,"percentage":0,"nextResetTime":1795231968998u64,"usageDetails":[{"modelCode":"must-not-retain"}]}
        ]}})
    }
    #[test]
    fn glm_monitor_preserves_raw_rows_without_inventing_semantics() {
        let normalized = normalize_observation("glm_monitor_api", &glm_monitor_body()).unwrap();
        assert_eq!(normalized["data"]["level"], json!("max"));
        let rows = normalized["data"]["limits"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["type"], json!("TOKENS_LIMIT"));
        assert_eq!(rows[0]["unit"], json!(3));
        assert_eq!(rows[0]["number"], json!(5));
        assert_eq!(rows[0]["percentage"], json!(17));
        assert_eq!(rows[0]["nextResetTime"], json!(1793128801192u64));
        assert_eq!(rows[2]["remaining"], json!(4000));
        assert_eq!(rows[2]["currentValue"], json!(0));
        assert_eq!(normalized["percent_basis"], json!("consumed"));
        assert_eq!(normalized["counter_unit"], json!("unqualified"));
        assert!(rows[2].get("usageDetails").is_none());
        assert_eq!(
            normalize_observation("glm_monitor_api", &normalized).unwrap(),
            normalized
        );
        // A business error rides an HTTP 200; it is a rejection, not quota.
        let rejected = json!({"code":1315,"success":false,"msg":"wrong product","data":{"level":"max","limits":[]}});
        assert_eq!(
            normalize_observation("glm_monitor_api", &rejected)
                .unwrap_err()
                .code,
            "upstream_rejection"
        );
        let mut format_errors = vec![
            json!({"success":true,"code":200,"data":{"level":"max","limits":[]}}),
            json!({"success":true,"code":200,"data":{"level":"max","limits":[
                {"type":"CREDIT_LIMIT","unit":3,"number":5,"usage":12000,"currentValue":1438}
            ]}}),
        ];
        let mut unknown_type = glm_monitor_body();
        unknown_type["data"]["limits"][0]["type"] = json!("FUTURE_LIMIT");
        format_errors.push(unknown_type);
        let mut duplicate = glm_monitor_body();
        let repeated_row = duplicate["data"]["limits"][0].clone();
        duplicate["data"]["limits"]
            .as_array_mut()
            .unwrap()
            .push(repeated_row);
        format_errors.push(duplicate);
        let mut float_percent = glm_monitor_body();
        float_percent["data"]["limits"][0]["percentage"] = json!(17.5);
        format_errors.push(float_percent);
        for body in format_errors {
            assert_eq!(
                normalize_observation("glm_monitor_api", &body)
                    .unwrap_err()
                    .code,
                "source_format_error"
            );
        }
        // A complete counter triple without percentage stays qualified.
        let mut counters_only = glm_monitor_body();
        counters_only["data"]["limits"][2]
            .as_object_mut()
            .unwrap()
            .remove("percentage");
        let normalized = normalize_observation("glm_monitor_api", &counters_only).unwrap();
        assert!(normalized["data"]["limits"][2].get("percentage").is_none());
    }

    fn stepfun_usage_body() -> Value {
        json!({
            "account": {"id":"acct-must-not-retain"},
            "observed_at_ms": 1793138236124u64,
            "plan": {"state":"known","family":"token","name":"Token-Pro","subscription":{"id":"sub-must-not-retain","expires_at_ms":1798618579000u64}},
            "quota": {"state":"known","allowed":true,"reason":null,"windows":[],
                      "credit_buckets":[{"type":"subscription","total":"8000000000","remaining":"7771085440","used_percent":2.8614319999999998,"resets_at_ms":1795114271000u64,"expires_at_ms":1798664379000u64}]},
            "schema_version": 1,
            "scope": "personal_account"
        })
    }
    #[test]
    fn stepfun_usage_is_schema_gated_and_retains_exact_counters_only() {
        let normalized = normalize_observation("stepfun_usage_api", &stepfun_usage_body()).unwrap();
        assert_eq!(normalized["schema_version"], json!(1));
        assert_eq!(normalized["observed_at_ms"], json!(1793138236124u64));
        assert_eq!(normalized["plan"]["name"], json!("Token-Pro"));
        assert_eq!(
            normalized["quota"]["credit_buckets"][0]["remaining"],
            json!("7771085440")
        );
        assert_eq!(
            normalized["quota"]["credit_buckets"][0]["resets_at_ms"],
            json!(1795114271000u64)
        );
        assert_eq!(normalized["percent_basis"], json!("counters_exact"));
        assert!(
            normalized["quota"]["credit_buckets"][0]
                .get("used_percent")
                .is_none()
        );
        let text = normalized.to_string();
        assert!(!text.contains("acct-must-not-retain"));
        assert!(!text.contains("sub-must-not-retain"));
        // The provider may report a null timestamp for a bucket whose counters
        // are present: that is absent evidence, not a schema change.
        let mut null_times = stepfun_usage_body();
        null_times["quota"]["credit_buckets"][0]["resets_at_ms"] = Value::Null;
        null_times["quota"]["credit_buckets"][0]["expires_at_ms"] = Value::Null;
        let normalized = normalize_observation("stepfun_usage_api", &null_times).unwrap();
        let bucket = &normalized["quota"]["credit_buckets"][0];
        assert!(bucket.get("resets_at_ms").is_none());
        assert!(bucket.get("expires_at_ms").is_none());
        assert_eq!(bucket["remaining"], json!("7771085440"));
        assert_eq!(
            normalize_observation("stepfun_usage_api", &normalized).unwrap(),
            normalized
        );
        // A mixed bucket keeps the timestamp the provider did report.
        let mut mixed = stepfun_usage_body();
        mixed["quota"]["credit_buckets"][0]["resets_at_ms"] = Value::Null;
        let normalized = normalize_observation("stepfun_usage_api", &mixed).unwrap();
        let bucket = &normalized["quota"]["credit_buckets"][0];
        assert!(bucket.get("resets_at_ms").is_none());
        assert_eq!(bucket["expires_at_ms"], json!(1798664379000u64));
        let mut unknown_state = stepfun_usage_body();
        unknown_state["quota"]["state"] = json!("unknown");
        assert_eq!(
            normalize_observation("stepfun_usage_api", &unknown_state)
                .unwrap_err()
                .code,
            "observation_failed"
        );
        let mut format_errors = Vec::new();
        let mut version = stepfun_usage_body();
        version["schema_version"] = json!(2);
        format_errors.push(version);
        let mut windows = stepfun_usage_body();
        windows["quota"]["windows"] = json!([{"unqualified":"row"}]);
        format_errors.push(windows);
        let mut exponent = stepfun_usage_body();
        exponent["quota"]["credit_buckets"][0]["total"] = json!("8e9");
        format_errors.push(exponent);
        // A non-null timestamp must still be an unsigned epoch.
        let mut reset_type = stepfun_usage_body();
        reset_type["quota"]["credit_buckets"][0]["resets_at_ms"] = json!("tomorrow");
        format_errors.push(reset_type);
        let mut expiry_type = stepfun_usage_body();
        expiry_type["quota"]["credit_buckets"][0]["expires_at_ms"] = json!(-1);
        format_errors.push(expiry_type);
        // An allowed read that also names a denial reason contradicts itself,
        // even when the reason carries no words.
        let mut rejected_state = stepfun_usage_body();
        rejected_state["quota"]["reason"] = json!("paused");
        format_errors.push(rejected_state);
        let mut rejected_empty = stepfun_usage_body();
        rejected_empty["quota"]["reason"] = json!("");
        format_errors.push(rejected_empty);
        let mut missing_allowed = stepfun_usage_body();
        missing_allowed["quota"]
            .as_object_mut()
            .unwrap()
            .remove("allowed");
        format_errors.push(missing_allowed);
        let mut non_boolean_allowed = stepfun_usage_body();
        non_boolean_allowed["quota"]["allowed"] = json!("yes");
        format_errors.push(non_boolean_allowed);
        let mut non_string_reason = stepfun_usage_body();
        non_string_reason["quota"]["allowed"] = json!(false);
        non_string_reason["quota"]["reason"] = json!(429);
        format_errors.push(non_string_reason);
        for body in format_errors {
            assert_eq!(
                normalize_observation("stepfun_usage_api", &body)
                    .unwrap_err()
                    .code,
                "source_format_error"
            );
        }
    }

    #[test]
    fn stepfun_known_denial_is_an_observation_with_its_raw_reason() {
        let mut denied = stepfun_usage_body();
        denied["quota"]["allowed"] = json!(false);
        denied["quota"]["reason"] = json!("quota_exceeded");
        denied["quota"]["credit_buckets"][0]["remaining"] = json!("0");
        let normalized = normalize_observation("stepfun_usage_api", &denied).unwrap();
        assert_eq!(normalized["quota"]["state"], json!("known"));
        assert_eq!(normalized["quota"]["allowed"], json!(false));
        assert_eq!(normalized["quota"]["reason"], json!("quota_exceeded"));
        assert_eq!(
            normalized["quota"]["credit_buckets"][0]["remaining"],
            json!("0")
        );
        assert_eq!(
            normalized["quota"]["credit_buckets"][0]["total"],
            json!("8000000000")
        );
        assert!(
            normalized["quota"]["credit_buckets"][0]
                .get("used_percent")
                .is_none()
        );
        assert_eq!(
            normalize_observation("stepfun_usage_api", &normalized).unwrap(),
            normalized
        );
        // A denial without a named reason is still the provider's answer, and
        // an empty reason carries no words: both normalize to absence.
        let mut unnamed = denied.clone();
        unnamed["quota"]["reason"] = Value::Null;
        let mut empty = denied.clone();
        empty["quota"]["reason"] = json!("");
        for body in [unnamed, empty] {
            let normalized = normalize_observation("stepfun_usage_api", &body).unwrap();
            assert_eq!(normalized["quota"]["allowed"], json!(false));
            assert!(normalized["quota"].get("reason").is_none());
            assert_eq!(
                normalize_observation("stepfun_usage_api", &normalized).unwrap(),
                normalized
            );
        }
    }

    fn minimax_remains_body() -> Value {
        json!({"base_resp":{"status_code":0,"status_msg":"success"},"model_remains":[
            {"model_name":"general","start_time":1793124132831u64,"end_time":1793142132831u64,"remains_time":17999502,
             "current_interval_total_count":0,"current_interval_usage_count":0,"current_interval_remaining_percent":100,"current_interval_status":1,
             "weekly_start_time":1793068800000u64,"weekly_end_time":1793587200000u64,"weekly_remains_time":44694902,
             "current_weekly_total_count":0,"current_weekly_usage_count":0,"current_weekly_remaining_percent":100,"current_weekly_status":3},
            {"model_name":"video","current_interval_remaining_percent":100,"current_interval_status":3,
             "current_weekly_remaining_percent":100,"current_weekly_status":3}
        ]})
    }
    #[test]
    fn minimax_remains_keep_percent_rows_and_never_interpret_status_or_counts() {
        let normalized =
            normalize_observation("minimax_plan_remains_api", &minimax_remains_body()).unwrap();
        let rows = normalized["model_remains"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["model_name"], json!("general"));
        assert_eq!(rows[0]["current_interval_remaining_percent"], json!(100));
        assert_eq!(rows[0]["current_interval_status"], json!(1));
        assert_eq!(rows[0]["start_time"], json!(1793124132831u64));
        assert_eq!(rows[0]["end_time"], json!(1793142132831u64));
        assert_eq!(rows[0]["weekly_start_time"], json!(1793068800000u64));
        assert_eq!(rows[0]["weekly_end_time"], json!(1793587200000u64));
        assert_eq!(rows[0]["remains_time"], json!(17999502));
        assert!(rows[0].get("current_interval_total_count").is_none());
        assert!(rows[0].get("weekly_remains_time").is_none());
        assert_eq!(normalized["percent_basis"], json!("remaining"));
        assert_eq!(normalized["counter_fields"], json!("not_retained"));
        assert_eq!(
            normalize_observation("minimax_plan_remains_api", &normalized).unwrap(),
            normalized
        );
        let rejected = json!({"base_resp":{"status_code":2057,"status_msg":"not token plan token"},"model_remains":[]});
        assert_eq!(
            normalize_observation("minimax_plan_remains_api", &rejected)
                .unwrap_err()
                .code,
            "upstream_rejection"
        );
        let mut format_errors = Vec::new();
        let mut duplicate = minimax_remains_body();
        let repeated_row = duplicate["model_remains"][0].clone();
        duplicate["model_remains"]
            .as_array_mut()
            .unwrap()
            .push(repeated_row);
        format_errors.push(duplicate);
        let mut no_percent = minimax_remains_body();
        no_percent["model_remains"][0]
            .as_object_mut()
            .unwrap()
            .remove("current_interval_remaining_percent");
        no_percent["model_remains"][0]
            .as_object_mut()
            .unwrap()
            .remove("current_weekly_remaining_percent");
        format_errors.push(no_percent);
        format_errors.push(json!({"base_resp":{"status_code":0},"model_remains":[]}));
        for body in format_errors {
            assert_eq!(
                normalize_observation("minimax_plan_remains_api", &body)
                    .unwrap_err()
                    .code,
                "source_format_error"
            );
        }
    }

    #[tokio::test]
    async fn glm_monitor_transport_sends_raw_authorization_header() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = tempfile::tempdir().unwrap();
        let store = crate::storage::Store::at(dir.path().into());
        let owner = crate::secrets::owner_tag(&store, "provider", "glm-test").unwrap();
        let key_ref = crate::secrets::put(&store, &owner, b"synthetic-glm-key").unwrap();
        let provider = Provider {
            integration: Some("glm-coding-plan".into()),
            auth: Some(crate::config::Auth::ApiKey { key_ref }),
            ..Default::default()
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let body = glm_monitor_body().to_string();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                let count = socket.read(&mut chunk).await.unwrap();
                assert!(count > 0 && request.len() + count <= 8192);
                request.extend_from_slice(&chunk[..count]);
            }
            let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
            assert!(request.starts_with("get /api/monitor/usage/quota/limit http/1.1\r\n"));
            assert!(request.contains("\r\nauthorization: synthetic-glm-key\r\n"));
            assert!(!request.contains("bearer"));
            let response = format!(
                "HTTP/1.1 200 fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
        });
        let url = format!("http://{address}/api/monitor/usage/quota/limit");
        let destination = ObservationDestination {
            url: &url,
            ..GLM_MONITOR_DESTINATION
        };
        let result = acquire_observation(&store, &Config::empty(), &provider, destination).await;
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
        let acquired = result.unwrap();
        assert_eq!(acquired.status, 200);
        assert_eq!(acquired.data["data"]["level"], json!("max"));
    }
}
