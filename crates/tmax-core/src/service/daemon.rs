//! Authoritative loaded state, surface lifecycle, and the sole-owner loop.
#[cfg(windows)]
use super::control::CONTROL_SECONDS;
#[cfg(unix)]
use super::control_transport::{socket_path, validate_control_path};
use super::{
    address,
    control::{MANAGEMENT_PROTOCOL, retained_session_arguments, serve_control},
    control_transport, failure, supervisor, web,
};
#[cfg(windows)]
use crate::Error;
use crate::{
    Request, Result,
    config::Config,
    gateway::{Runtime, Snapshot},
    storage::Store,
};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{Mutex, Notify, watch},
    task::{JoinHandle, JoinSet},
};
use uuid::Uuid;

struct InferenceListener(TcpListener);
impl axum::serve::Listener for InferenceListener {
    type Io = tokio::net::TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            let (stream, address) = axum::serve::Listener::accept(&mut self.0).await;
            match stream.set_nodelay(true) {
                Ok(()) => return (stream, address),
                Err(error) => {
                    eprintln!(
                        "tmax: rejecting inference connection: cannot set TCP_NODELAY: {error}"
                    );
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.0.local_addr()
    }
}

pub(super) struct Surface {
    pub(super) address: SocketAddr,
    pub(super) shutdown: watch::Sender<bool>,
    pub(super) task: JoinHandle<()>,
    #[cfg(windows)]
    pub(super) listener_closed: Option<watch::Receiver<bool>>,
}
impl Surface {
    async fn stop(self) {
        let _ = self.shutdown.send(true);
        self.task.abort();
        let _ = self.task.await;
    }
    #[cfg(windows)]
    async fn stop_web(self, owner: &Shutdown) -> Result<()> {
        let _ = self.shutdown.send(true);
        let mut closed = self.listener_closed.expect("Web listener completion");
        let release = tokio::time::timeout(Duration::from_secs(CONTROL_SECONDS), async {
            while !*closed.borrow_and_update() {
                closed.changed().await.map_err(|_| {
                    failure(
                        "daemon_control_failed",
                        "Cannot establish Web listener release",
                    )
                })?;
            }
            Ok::<_, Error>(())
        })
        .await;
        if !matches!(release, Ok(Ok(()))) {
            self.task.abort();
            let _ = self.task.await;
            return Err(failure(
                "daemon_control_failed",
                "Web listener did not release within its finite shutdown deadline",
            ));
        }
        // Do not await the response-serving task from its own Web stop request.
        // The owner drains it after private-control instances have closed.
        let mut tasks = owner.web_tasks.lock().expect("Web shutdown tasks");
        tasks.retain(|task| !task.is_finished());
        tasks.push(self.task);
        Ok(())
    }
}
pub(super) struct Shutdown {
    requested: Notify,
    stopping: AtomicBool,
    restart: AtomicBool,
    released: watch::Sender<Option<Result<()>>>,
    #[cfg(windows)]
    endpoints_drained: watch::Sender<Option<Result<()>>>,
    #[cfg(windows)]
    web_tasks: std::sync::Mutex<Vec<JoinHandle<()>>>,
}
impl Shutdown {
    pub(super) fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
    }
    pub(super) fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
        self.stopping.store(true, Ordering::Release);
        self.requested.notify_one();
    }
    pub(super) fn new() -> Self {
        let (released, _) = watch::channel(None);
        Self {
            requested: Notify::new(),
            stopping: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            released,
            #[cfg(windows)]
            endpoints_drained: watch::channel(None).0,
            #[cfg(windows)]
            web_tasks: std::sync::Mutex::new(Vec::new()),
        }
    }
    pub(super) async fn wait_released(&self) -> Result<()> {
        let mut released = self.released.subscribe();
        loop {
            if let Some(result) = released.borrow_and_update().clone() {
                return result;
            }
            released.changed().await.map_err(|_| {
                failure(
                    "daemon_control_failed",
                    "Daemon ownership release could not be established",
                )
            })?;
        }
    }
    #[cfg(windows)]
    pub(super) async fn wait_endpoints_drained(&self) -> Result<()> {
        let mut complete = self.endpoints_drained.subscribe();
        loop {
            if let Some(result) = complete.borrow_and_update().clone() {
                return result;
            }
            complete.changed().await.map_err(|_| {
                failure(
                    "daemon_control_failed",
                    "Cannot establish Windows control endpoint completion",
                )
            })?;
        }
    }
}
pub(super) struct Daemon {
    store: Store,
    process: String,
    runtime: Arc<Runtime>,
    inference: Option<Surface>,
    web: Option<Surface>,
    loaded: Option<(Config, String)>,
    loaded_metadata: Option<Arc<crate::catalog::Snapshot>>,
    key_state: String,
    shutdown: Arc<Shutdown>,
}
pub(super) type Shared = Arc<Mutex<Daemon>>;

pub(super) fn absent() -> Value {
    json!({"daemon":{"discovery_state":"absent","reason_code":null,"identity":null,"inference":null,"web":null},"gateway":{"ready":false,"listen":null,"key_ref":null,"config_revision":null},"shared_key":{"loaded_reference":null,"loaded_state":"absent"},"publication":{"snapshot_state":"absent","model_count":null},"limits":crate::gateway::limits(),"unmanaged_clients":"unknown"})
}
impl Daemon {
    pub(super) fn new(
        store: Store,
        process: String,
        runtime: Arc<Runtime>,
        shutdown: Arc<Shutdown>,
    ) -> Self {
        Self {
            store,
            process,
            runtime,
            inference: None,
            web: None,
            loaded: None,
            loaded_metadata: None,
            key_state: "absent".into(),
            shutdown,
        }
    }
    pub(super) fn store(&self) -> &Store {
        &self.store
    }
    pub(super) fn process(&self) -> &str {
        &self.process
    }
    pub(super) fn shutdown(&self) -> &Arc<Shutdown> {
        &self.shutdown
    }
    pub(super) fn runtime_stop(&self) -> usize {
        self.runtime.stop()
    }
    pub(super) fn loaded_view(&self) -> Value {
        let quota = self.loaded.as_ref().map(|(config, _)| {
            config
                .providers
                .keys()
                .map(|id| {
                    let status = crate::observations::quota_status(&self.store, config, id, true)
                        .unwrap_or_else(
                            |error| json!({"state":"unavailable","reason_code":error.code}),
                        );
                    (id.clone(), status)
                })
                .collect::<serde_json::Map<String, Value>>()
        });
        json!({"configuration":self.loaded.as_ref().map(|v|&v.0),"revision":self.loaded.as_ref().map(|v|&v.1),"metadata":self.loaded_metadata.as_deref(),"quota_suspensions":quota})
    }
    pub(super) fn preview_activation(&self, candidate: Option<&Config>) -> Result<Value> {
        if let Some(candidate) = candidate {
            crate::config::validate(candidate)?;
            let sessions = self.runtime.activate_bindings(candidate, true)?;
            let restart = match (&self.inference, &candidate.gateway) {
                (Some(listener), Some(gateway)) => {
                    address(&gateway.listen, false)? != listener.address
                }
                _ => false,
            };
            let managed = candidate
                .agents
                .iter()
                .filter(|(_, target)| {
                    target
                        .providers
                        .values()
                        .any(|entry| entry.is_relayed(candidate))
                })
                .map(|(id, _)| id)
                .collect::<Vec<_>>();
            Ok(
                json!({"state":"available","session_source":"daemon","loaded_revision":self.loaded.as_ref().map(|(_, revision)|revision),"sessions":sessions,"listener":{"state":if restart{"restart_required"}else{"unchanged"},"managed_dependencies":managed,"unmanaged_clients":"unknown"}}),
            )
        } else {
            Err(failure(
                "invalid_argument",
                "Missing typed activation candidate",
            ))
        }
    }
    pub(super) fn view(&self) -> Value {
        let image = super::running_image();
        let identity = json!({"config_path":self.store.root.join("tmax.toml"),"process_instance":self.process,"pid":std::process::id(),"executable_version":env!("CARGO_PKG_VERSION"),"executable_path":image.map(|(path,_)|path),"executable_sha256":image.map(|(_,digest)|digest),"management_protocol_version":MANAGEMENT_PROTOCOL,"loaded_revision":self.loaded.as_ref().map(|v|&v.1)});
        let surface = |s: &Option<Surface>| {
            s.as_ref().map_or_else(||json!({"state":"stopped","listen":null,"url":null}),|s|json!({"state":if s.task.is_finished(){"unavailable"}else{"running"},"listen":s.address.to_string(),"url":format!("http://{}",s.address)}))
        };
        let key_ref = self
            .loaded
            .as_ref()
            .and_then(|v| v.0.gateway.as_ref())
            .map(|p| &p.key_ref);
        let count = self.loaded.as_ref().map(|v| {
            crate::gateway::publication(&v.0)["data"]
                .as_array()
                .map_or(0, Vec::len)
        });
        let loaded_network=self.loaded.as_ref().map(|(config,revision)|crate::operations::network_view(config,revision,revision!="absent","loaded")["policy"].clone()).unwrap_or_else(||json!({"snapshot_state":"absent","configuration_revision":null,"configured":null,"effective":null,"reason_code":"no_loaded_snapshot"}));
        let mut inference = surface(&self.inference);
        if inference["state"] == "running" && self.key_state != "ready" {
            inference["state"] = json!("unavailable");
        }
        let dependencies=self.loaded.as_ref().map(|(config,_)|config.agents.iter().filter(|(_,target)|target.providers.values().any(|entry|entry.is_relayed(config))).map(|(id,_)|json!({"kind":"agent_target","id":id,"scope":"configured_gateway_entry"})).collect::<Vec<_>>()).unwrap_or_default();
        let stopping = self.shutdown.stopping.load(Ordering::Acquire);
        json!({"daemon":{"discovery_state":if stopping{"unavailable"}else{"compatible"},"reason_code":if stopping{json!("daemon_stopping")}else{Value::Null},"identity":identity,"inference":inference,"web":surface(&self.web),"caller_version":env!("CARGO_PKG_VERSION"),"version_relation":"same"},"gateway":{"ready":!stopping&&self.inference.as_ref().is_some_and(|s|!s.task.is_finished())&&self.key_state=="ready","listen":self.inference.as_ref().map(|s|s.address.to_string()),"key_ref":key_ref,"config_revision":self.loaded.as_ref().map(|v|&v.1)},"shared_key":{"loaded_reference":key_ref,"loaded_state":self.key_state},"publication":{"snapshot_state":if self.loaded.is_some(){"available"}else{"absent"},"model_count":count},"network":{"loaded":loaded_network},"dependencies":dependencies,"active_requests":self.runtime.active(),"sessions":self.runtime.binding_summary(),"failures":self.runtime.history.failure_summary(),"limits":crate::gateway::limits(),"unmanaged_clients":"unknown","supervision":supervisor::local_view(&self.store,&self.process)})
    }
    pub(super) async fn activate(&mut self, revision: Option<&str>) -> Result<Value> {
        let loaded = crate::config::load(&self.store)?;
        if revision.is_some_and(|r| r != loaded.revision) {
            return Err(failure(
                "inputs_changed",
                "Configuration changed before activation",
            ));
        }
        if let (Some(listener), Some(gateway)) = (&self.inference, &loaded.config.gateway)
            && address(&gateway.listen, false)? != listener.address
        {
            return Err(failure(
                "listener_restart_required",
                "Saved listener address requires explicit gateway restart",
            ));
        }
        let previous = self.runtime.snapshot.read().expect("snapshot lock").clone();
        let metadata = crate::catalog::read(&self.store, "accepted")?.map(Arc::new);
        crate::reasoning::validate(&loaded.config, metadata.as_deref())?;
        let snapshot = if let Some(gateway) = &loaded.config.gateway {
            let retained = previous
                .as_ref()
                .filter(|s| {
                    s.config
                        .gateway
                        .as_ref()
                        .is_some_and(|p| p.key_ref == gateway.key_ref)
                })
                .map(|s| s.key.clone());
            let key = if retained.is_some() {
                retained
            } else {
                crate::gateway::credential(self.store.clone(), gateway.key_ref.clone())
                    .await
                    .ok()
            };
            self.key_state = if key.as_ref().is_some_and(|k| !k.is_empty()) {
                "ready"
            } else {
                "unavailable"
            }
            .into();
            key.filter(|key| !key.is_empty())
                .map(|key| {
                    crate::provider_integration::client(&loaded.config).map(|client| {
                        Arc::new(Snapshot {
                            client,
                            config: loaded.config.clone(),
                            revision: loaded.revision.clone(),
                            key,
                            metadata: metadata.clone(),
                            usage_sources: Arc::new(crate::usage::source::UsageSources::load(
                                &self.store,
                                &loaded.config,
                            )),
                        })
                    })
                })
                .transpose()?
        } else {
            self.key_state = "absent".into();
            None
        };
        let runtime = self.runtime.clone();
        let mut authority = runtime.snapshot.write().expect("snapshot lock");
        let changes = runtime.activate_bindings(&loaded.config, true)?;
        crate::inputs::activate(&self.store, &loaded.config, &loaded.revision)?;
        runtime.activate_bindings(&loaded.config, false)?;
        *authority = snapshot;
        drop(authority);
        self.loaded = Some((loaded.config, loaded.revision));
        self.loaded_metadata = metadata;
        let view = self.view();
        let blocked = self.inference.is_some()
            && self
                .loaded
                .as_ref()
                .is_some_and(|(config, _)| config.gateway.is_some())
            && self.key_state != "ready";
        Ok(
            json!({"_code":if blocked{json!("runtime_blocked")}else{Value::Null},"activation":"active","revision":self.loaded.as_ref().map(|v|&v.1),"serving_state":if self.inference.is_none(){"stopped"}else if self.key_state=="ready"{"ready"}else{"blocked"},"impact":changes,"daemon":view["daemon"],"gateway":view["gateway"],"shared_key":view["shared_key"],"next_action":if blocked{json!("Inspect stored shared-key availability; explicitly replace missing or unsupported key material")}else{Value::Null}}),
        )
    }
    async fn start_inference(&mut self, expected: Option<SocketAddr>) -> Result<Value> {
        if let Some(listener) = self.inference.as_ref() {
            if listener.task.is_finished() {
                return Err(failure(
                    "listener_unavailable",
                    "Inference listener is unavailable; inspect the owned service and explicitly restart",
                ));
            }
            return Ok(self.lifecycle("inference", "reused", None));
        }
        let current = crate::config::load(&self.store)?;
        let gateway = current.config.gateway.as_ref().ok_or_else(|| {
            failure(
                "gateway_unconfigured",
                "Configure the gateway explicitly before starting it",
            )
        })?;
        let requested = address(&gateway.listen, false)?;
        if expected.is_some_and(|value| value != requested) {
            return Err(failure(
                "restart_required",
                "Saved inference address differs from the acknowledged service address; explicitly restart to adopt it",
            ));
        }
        // Validate cold-start credentials before touching an existing listener.
        let key = crate::gateway::credential(self.store.clone(), gateway.key_ref.clone()).await?;
        if key.is_empty() {
            return Err(failure(
                "credential_unavailable",
                "Shared key is unavailable; explicitly replace it",
            ));
        }
        let client = crate::provider_integration::client(&current.config)?;
        let metadata = crate::catalog::read(&self.store, "accepted")?.map(Arc::new);
        crate::reasoning::validate(&current.config, metadata.as_deref())?;
        let same = self
            .inference
            .as_ref()
            .is_some_and(|s| s.address == requested);
        let prepared = if same {
            None
        } else {
            Some(TcpListener::bind(requested).await.map_err(|_|failure("endpoint_occupied","Requested inference endpoint is occupied or unavailable; no fallback attempted"))?)
        };
        let interrupted = if self.inference.is_some() {
            self.runtime.stop()
        } else {
            0
        };
        if let Some(listener) = self.inference.take() {
            listener.stop().await;
        }
        let listener = if let Some(listener) = prepared {
            listener
        } else {
            match TcpListener::bind(requested).await {
                Ok(listener) => listener,
                Err(_) => {
                    return Ok(
                        json!({"_code":"saved_not_active","lifecycle":{"surface":"inference","action":"stopped"},"interrupted_requests":interrupted,"error":{"code":"endpoint_occupied","message":"Inference stopped but requested endpoint could not be rebound; inspect conflict and explicitly start"},"daemon":self.view()["daemon"]}),
                    );
                }
            }
        };
        {
            let mut authority = self.runtime.snapshot.write().expect("snapshot lock");
            if let Err(error) =
                crate::inputs::activate(&self.store, &current.config, &current.revision).and_then(
                    |_| {
                        self.runtime
                            .activate_bindings(&current.config, false)
                            .map(|_| ())
                    },
                )
            {
                return Ok(
                    json!({"_code":"saved_not_active","lifecycle":{"surface":"inference","action":"stopped"},"interrupted_requests":interrupted,"error":error}),
                );
            }
            *authority = Some(Arc::new(Snapshot {
                config: current.config.clone(),
                revision: current.revision.clone(),
                key,
                client,
                metadata,
                usage_sources: Arc::new(crate::usage::source::UsageSources::load(
                    &self.store,
                    &current.config,
                )),
            }));
        }
        self.loaded = Some((current.config, current.revision));
        self.key_state = "ready".into();
        self.runtime.open();
        let (shutdown, mut cancelled) = watch::channel(false);
        let runtime = self.runtime.clone();
        let task = tokio::spawn(async move {
            let _ = axum::serve(InferenceListener(listener), crate::gateway::router(runtime))
                .with_graceful_shutdown(async move {
                    let _ = cancelled.changed().await;
                })
                .await;
        });
        self.inference = Some(Surface {
            address: requested,
            shutdown,
            task,
            #[cfg(windows)]
            listener_closed: None,
        });
        let mut value = self.lifecycle("inference", "started", Some(requested));
        value["interrupted_requests"] = json!(interrupted);
        Ok(value)
    }
    fn lifecycle(&self, surface: &str, action: &str, requested: Option<SocketAddr>) -> Value {
        let mut value = self.view();
        value["lifecycle"] = json!({"surface":surface,"action":action,"requested_listen":requested.map(|v|v.to_string()),"actual_listen":if surface=="inference"{self.inference.as_ref()}else{self.web.as_ref()}.map(|v|v.address.to_string())});
        if action == "reused" {
            value["_code"] = json!("daemon_reused");
        }
        value
    }
    fn maybe_shutdown(&self) {
        if self.inference.is_none() && self.web.is_none() {
            self.shutdown.stopping.store(true, Ordering::Release);
            self.shutdown.requested.notify_one();
        }
    }
}

pub async fn run_service() -> Result<()> {
    let store = Store::discover()?;
    #[cfg(unix)]
    validate_control_path(&socket_path(&store))?;
    let Some(activation) = supervisor::enter(&store).await? else {
        return Ok(());
    };
    let Some(ownership) = store.try_lock("daemon-owner")? else {
        return if super::control::rpc(&store, "status", None, None)
            .await?
            .is_some()
        {
            Ok(())
        } else {
            Err(failure(
                "daemon_identity_unavailable",
                "The existing owner could not be identified; no second daemon was started",
            ))
        };
    };
    let activation_id = activation.activation.clone();
    let generation = activation.generation;
    let result = run_owned(store.clone(), ownership, Some(activation)).await;
    if let Err(error) = &result {
        let _ = supervisor::record_exit(&store, &activation_id, generation, error);
    }
    result
}
async fn run_owned(
    store: Store,
    ownership: crate::storage::LockGuard,
    activation: Option<supervisor::Activation>,
) -> Result<()> {
    let mut listener = control_transport::Listener::bind(&store).await?;
    let process = Uuid::new_v4().to_string();
    let runtime = Runtime::new(store.clone(), process.clone())?;
    let shutdown = Arc::new(Shutdown::new());
    let state = Arc::new(Mutex::new(Daemon::new(
        store.clone(),
        process,
        runtime,
        shutdown.clone(),
    )));
    if let Some(activation) = activation {
        let _guard = supervisor::state_lock(&store)?;
        let record = supervisor::current(&store, &activation)?;
        let mut daemon = state.lock().await;
        let mut blocked = None;
        if record.requested.inference {
            match daemon.start_inference(record.inference_listen).await {
                Ok(value) if value["gateway"]["ready"] == true => {}
                Ok(_) => {
                    blocked = Some(failure(
                        "service_readiness_failed",
                        "Inference did not become ready",
                    ))
                }
                Err(error) => blocked = Some(error),
            }
        }
        if record.requested.web {
            match web::start(state.clone(), record.web_listen).await {
                Ok(surface) => daemon.web = Some(surface),
                Err(error) => {
                    if blocked.is_none() {
                        blocked = Some(error);
                    }
                }
            }
        }
        supervisor::acknowledge(
            &store,
            record,
            daemon.process(),
            daemon.inference.as_ref().map(|v| v.address),
            daemon.web.as_ref().map(|v| v.address),
            blocked.as_ref(),
        )?;
        if daemon.inference.is_none() && daemon.web.is_none() {
            let _ = crate::inputs::deactivate(&store);
            let _ = listener.release();
            return if let Some(error) = blocked {
                Err(error)
            } else {
                Ok(())
            };
        }
    }
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut acquisition: Option<JoinHandle<()>> = None;
    let connection_slots = Arc::new(tokio::sync::Semaphore::new(16));
    let mut controls = JoinSet::new();
    loop {
        tokio::select! {
            biased;
            _ = shutdown.requested.notified() => break,
            _ = controls.join_next(), if !controls.is_empty() => {},
            _ = interval.tick() => {
                if acquisition.as_ref().is_none_or(JoinHandle::is_finished) {
                    let captured = {
                        let daemon = state.lock().await;
                        daemon.loaded.as_ref().map(|v| (daemon.store.clone(), v.0.clone()))
                    };
                    if let Some((store, config)) = captured {
                        acquisition = Some(tokio::spawn(async move {
                            let _ = tokio::join!(
                                crate::inputs::automatic_tick(&store, &config),
                                crate::observations::automatic_quota_tick(&store, &config),
                            );
                        }));
                    }
                }
            },
            connection=listener.accept()=>{let stream=connection?;let Ok(slot)=connection_slots.clone().try_acquire_owned()else{drop(stream);continue};let state=state.clone();controls.spawn(async move{let _slot=slot;serve_control(state,stream).await});}
        }
    }
    if let Some(task) = acquisition {
        task.abort();
        let _ = task.await;
    }
    let daemon = state.lock().await;
    let _ = daemon.runtime.stop();
    let inputs_released = crate::inputs::deactivate(&store);
    drop(daemon);
    let endpoint_released = listener.release();
    // A stop acknowledgement is a completion boundary, not a shutdown request.
    // No old runtime publication can follow release of the one owner lock.
    drop(ownership);
    let released = inputs_released.and(endpoint_released);
    let _ = shutdown.released.send_replace(Some(released.clone()));
    while controls.join_next().await.is_some() {}
    #[cfg(windows)]
    {
        let _ = shutdown
            .endpoints_drained
            .send_replace(Some(released.clone()));
        let tasks = std::mem::take(&mut *shutdown.web_tasks.lock().expect("Web shutdown tasks"));
        for mut task in tasks {
            // Connections can now finish their self-stop response. Do not wait
            // on them before signalling the private endpoint drain boundary.
            if tokio::time::timeout(Duration::from_secs(CONTROL_SECONDS), &mut task)
                .await
                .is_err()
            {
                task.abort();
                let _ = task.await;
            }
        }
    }
    released?;
    if shutdown.restart.load(Ordering::Acquire) {
        Err(failure(
            "service_restart_requested",
            "The native manager must start the recorded replacement",
        ))
    } else {
        Ok(())
    }
}

pub(super) async fn daemon_control(
    state: &Shared,
    daemon: &mut Daemon,
    request: Request,
) -> Result<Value> {
    if !matches!(request.command.as_slice(), [group, action] if matches!((group.as_str(),action.as_str()),("gateway","start"|"stop")|("web","open"|"stop")))
    {
        return daemon_control_inner(state, daemon, request).await;
    }
    let coordinated = supervisor::read(daemon.store())?
        .filter(|record| record.process.as_deref() == Some(daemon.process()));
    let _guard = coordinated
        .as_ref()
        .map(|_| supervisor::state_lock(daemon.store()))
        .transpose()?;
    let mut record = coordinated
        .as_ref()
        .map(|record| supervisor::current(daemon.store(), record))
        .transpose()?;
    if let Some(record) = &mut record {
        let allowed = match request.command.as_slice() {
            [group, action] if group == "gateway" && action == "start" => {
                record.requested.inference
            }
            [group, action] if group == "web" && action == "open" => record.requested.web,
            _ => true,
        };
        if !allowed {
            return Err(failure(
                "inputs_changed",
                "A newer lifecycle operation stopped this listener before startup",
            ));
        }
        if request.command[1] == "stop" {
            record.advance()?;
            if request.command[0] == "gateway" {
                record.requested.inference = false;
                record.inference_listen = None;
            } else {
                record.requested.web = false;
                record.web_listen = None;
            }
            supervisor::save(daemon.store(), record)?;
        }
    }
    let result = daemon_control_inner(state, daemon, request).await;
    if let Some(record) = record {
        supervisor::acknowledge(
            daemon.store(),
            record,
            daemon.process(),
            daemon.inference.as_ref().map(|v| v.address),
            daemon.web.as_ref().map(|v| v.address),
            result.as_ref().err(),
        )?;
    }
    result
}

async fn daemon_control_inner(
    state: &Shared,
    daemon: &mut Daemon,
    request: Request,
) -> Result<Value> {
    let group = request.command.first().map(String::as_str).unwrap_or("");
    let action = request.command.get(1).map(String::as_str).unwrap_or("");
    match (group, action) {
        ("gateway", "start") => {
            let expected = supervisor::read(daemon.store())?
                .filter(|record| record.process.as_deref() == Some(daemon.process()))
                .and_then(|record| record.inference_listen);
            daemon.start_inference(expected).await
        }
        ("gateway", "stop") => {
            let interrupted = daemon.runtime.stop();
            if let Some(surface) = daemon.inference.take() {
                surface.stop().await;
            }
            let mut value = daemon.lifecycle("inference", "stopped", None);
            value["interrupted_requests"] = json!(interrupted);
            daemon.maybe_shutdown();
            Ok(value)
        }
        ("web", "open") => {
            let requested = request
                .arguments
                .get("listen")
                .and_then(|v| v.first())
                .map(|s| address(s, false))
                .transpose()?;
            if let Some(surface) = &daemon.web {
                if requested.is_some_and(|v| v != surface.address) {
                    return Err(failure(
                        "endpoint_conflict",
                        "Web listener already runs at another address; explicitly stop it first",
                    ));
                }
                return Ok(daemon.lifecycle("web", "reused", requested));
            }
            daemon.web = Some(web::start(state.clone(), requested).await?);
            Ok(daemon.lifecycle("web", "started", requested))
        }
        ("web", "stop") => {
            if let Some(surface) = daemon.web.take() {
                #[cfg(windows)]
                surface.stop_web(&daemon.shutdown).await?;
                #[cfg(unix)]
                surface.stop().await;
            }
            let value = daemon.lifecycle("web", "stopped", None);
            daemon.maybe_shutdown();
            Ok(value)
        }
        ("model", "explain") => {
            let (id, protocol, session) = retained_session_arguments(&request)?;
            let loaded = request
                .arguments
                .get("state")
                .and_then(|v| v.first())
                .is_some_and(|v| v == "loaded");
            let saved;
            let config = if loaded {
                &daemon
                    .loaded
                    .as_ref()
                    .ok_or_else(|| {
                        failure(
                            "runtime_unavailable",
                            "There is no loaded configuration to inspect",
                        )
                    })?
                    .0
            } else {
                saved = crate::config::load(&daemon.store)?;
                &saved.config
            };
            let at = request
                .arguments
                .get("at")
                .and_then(|v| v.first())
                .map(String::as_str);
            daemon
                .runtime
                .inspect_session(config, id, protocol, session, loaded, at)
        }
        ("history", "clear") => Ok(daemon.runtime.history.clear(request.dry_run)),
        ("history", _) => daemon.runtime.history.view(&request),
        ("usage", _) => Ok(daemon.runtime.history.usage()),
        _ => Err(failure(
            "unsupported_operation",
            "Unsupported daemon command",
        )),
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::super::control::rpc;
    use super::*;
    #[cfg(unix)]
    use tokio::io::AsyncWriteExt;
    #[cfg(windows)]
    use {super::super::windows_web, axum::Router};
    #[tokio::test]
    async fn loaded_view_exposes_daemon_pending_quota_without_changing_disk() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let text = "version=2\n[providers.p]\nintegration='opencode-go'\n";
        store.write_raw("tmax.toml", text.as_bytes()).unwrap();
        let config = crate::config::parse(text).unwrap();
        crate::inputs::reconcile(&store, &Config::empty(), &config, &[]).unwrap();
        let runtime = Runtime::new(store.clone(), "quota-view".into()).unwrap();
        let mut daemon = Daemon::new(
            store.clone(),
            "quota-view".into(),
            runtime,
            Arc::new(Shutdown::new()),
        );
        daemon.activate(None).await.unwrap();
        store
            .write_json("observations/heads.json", &json!({"heads":{},"quota":{}}))
            .unwrap();
        let before = std::fs::read(store.root.join("observations/heads.json")).unwrap();
        let snapshot = crate::inputs::Snapshot::capture_loaded(&store, &config, None);
        let ids = snapshot.provider_scope_binding("p").unwrap();
        let scope = (ids.0.as_str(), ids.1.as_str());
        let epoch = crate::observations::quota_epoch_for_binding(&snapshot, &config, "p", scope);
        let denial = crate::provider_integration::QuotaDenial {
            window: Some("monthly".into()),
        };
        assert!(
            crate::observations::test_fail_quota_denial(
                &store, &config, "p", scope, &epoch, &denial
            )
            .is_err()
        );
        let status = &daemon.loaded_view()["quota_suspensions"]["p"];
        assert_eq!(status["state"], "suspended");
        assert_eq!(status["persistence"], "pending");
        assert_eq!(status["durability"], "unconfirmed");
        assert_eq!(
            crate::observations::quota_status(&store, &config, "p", false).unwrap()["state"],
            "available"
        );
        assert_eq!(
            std::fs::read(store.root.join("observations/heads.json")).unwrap(),
            before
        );
        #[cfg(unix)]
        {
            let mut listener = control_transport::Listener::bind(&store).await.unwrap();
            let daemon = Arc::new(Mutex::new(daemon));
            let server = tokio::spawn(async move {
                loop {
                    let stream = listener.accept().await.unwrap();
                    serve_control(daemon.clone(), stream).await.unwrap();
                }
            });
            let loaded = crate::service::loaded_snapshot(&store)
                .await
                .unwrap()
                .unwrap();
            let projected = &loaded.quota_suspensions.unwrap()["p"];
            assert_eq!(projected["state"], "suspended");
            assert_eq!(projected["persistence"], "pending");
            assert_eq!(
                std::fs::read(store.root.join("observations/heads.json")).unwrap(),
                before
            );
            server.abort();
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn independent_commands_use_daemon_pending_quota() {
        const CHILD: &str = "TMAX_TEST_PENDING_QUOTA_CHILD";
        if let Some(home) = std::env::var_os(CHILD) {
            let store = Store::at(home.into());
            let command = |path: &[&str], operands: &[&str], args: &[(&str, &str)]| Request {
                command: path.iter().map(|s| (*s).into()).collect(),
                operands: operands.iter().map(|s| (*s).into()).collect(),
                arguments: args
                    .iter()
                    .map(|(k, v)| ((*k).into(), vec![(*v).into()]))
                    .collect(),
                dry_run: false,
                if_revision: None,
            };
            let explain = |state: &str, native: bool| {
                let mut args = vec![("protocol", "chat-completions"), ("state", state)];
                if native {
                    args.push(("target", "client"));
                }
                command(&["model", "explain"], &["dynamic"], &args)
            };
            let saved = crate::operations::test_dispatch(&store, &explain("file", false))
                .await
                .unwrap();
            assert_eq!(saved["selection"]["provider"], "p");
            for native in [false, true] {
                let loaded = crate::operations::test_dispatch(&store, &explain("loaded", native))
                    .await
                    .unwrap();
                assert_eq!(loaded["selection"]["provider"], "q");
                assert_eq!(loaded["excluded_candidates"][0]["qualified_model"], "p/m");
                assert_eq!(
                    loaded["excluded_candidates"][0]["reason_code"],
                    "quota_suspended"
                );
                assert_eq!(
                    loaded["excluded_candidates"][0]["quota_suspension"]["persistence"],
                    "pending"
                );
            }
            let loaded_snapshot = crate::service::loaded_snapshot(&store)
                .await
                .unwrap()
                .unwrap();
            let unknown = crate::routing::explain_loaded_effective(
                &store,
                &loaded_snapshot.file.config,
                "dynamic",
                "chat-completions",
                None,
                loaded_snapshot.metadata.as_ref(),
                None,
                Some(None),
            )
            .unwrap();
            assert_eq!(unknown["selection"]["provider"], "q");
            assert_eq!(
                unknown["excluded_candidates"][0]["reason_code"],
                "quota_state_unavailable"
            );
            let before = std::fs::read(store.root.join("observations/heads.json")).unwrap();
            let mut resume = command(&["provider", "quota-resume"], &["p"], &[]);
            resume.dry_run = true;
            let preview = crate::operations::test_dispatch(&store, &resume)
                .await
                .unwrap();
            assert_eq!(preview["quota_suspension"]["state"], "suspended");
            assert_eq!(
                preview["quota_suspension"]["views"]["file"]["state"],
                "available"
            );
            assert_eq!(
                preview["quota_suspension"]["views"]["loaded"]["persistence"],
                "pending"
            );
            assert_eq!(
                std::fs::read(store.root.join("observations/heads.json")).unwrap(),
                before
            );
            resume.dry_run = false;
            let result = crate::operations::test_dispatch(&store, &resume)
                .await
                .unwrap();
            assert_eq!(result["resumed"], true);
            return;
        }
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let mut config = Config::empty();
        for (id, priority) in [("p", 10), ("q", 1)] {
            let mut provider = crate::config::Provider {
                integration: Some(if id == "p" { "opencode-go" } else { "custom" }.into()),
                enabled: true,
                ..Default::default()
            };
            if id == "q" {
                provider
                    .endpoints
                    .insert("chat-completions".into(), "http://127.0.0.1:9/v1".into());
            }
            provider.models.insert(
                "m".into(),
                crate::config::Model {
                    enabled: true,
                    priority,
                    ..Default::default()
                },
            );
            config.providers.insert(id.into(), provider);
        }
        store
            .write_raw("tmax.toml", toml::to_string(&config).unwrap().as_bytes())
            .unwrap();
        crate::inputs::reconcile(&store, &Config::empty(), &config, &[]).unwrap();
        let initial = config.clone();
        for id in ["p", "q"] {
            let identity = crate::inputs::provider_identity(&store, &initial, id)
                .unwrap()
                .unwrap();
            let reference = crate::secrets::put(
                &store,
                &format!("provider:{identity}:{id}"),
                b"test-provider-key",
            )
            .unwrap();
            config.providers.get_mut(id).unwrap().auth =
                Some(crate::config::Auth::ApiKey { key_ref: reference });
        }
        config.model_aliases.push(crate::config::ModelAlias {
            id: "dynamic".into(),
            protocols: vec!["chat-completions".into()],
            candidates: vec!["p/m".into(), "q/m".into()],
            enabled: true,
            continuity: None,
            fallback: None,
            candidate_reasoning_effort: Default::default(),
        });
        config.agents.insert(
            "client".into(),
            crate::config::AgentTarget {
                agent: "opencode".into(),
                scope: directory.path().join("native"),
                providers: Default::default(),
                default: None,
                roles: Default::default(),
            },
        );
        store
            .write_raw("tmax.toml", toml::to_string(&config).unwrap().as_bytes())
            .unwrap();
        crate::inputs::reconcile(&store, &initial, &config, &[]).unwrap();
        let runtime = Runtime::new(store.clone(), "quota-command".into()).unwrap();
        let mut daemon = Daemon::new(
            store.clone(),
            "quota-command".into(),
            runtime,
            Arc::new(Shutdown::new()),
        );
        daemon.activate(None).await.unwrap();
        store
            .write_json("observations/heads.json", &json!({"heads":{},"quota":{}}))
            .unwrap();
        let snapshot = crate::inputs::Snapshot::capture_loaded(&store, &config, None);
        let ids = snapshot.provider_scope_binding("p").unwrap();
        let scope = (ids.0.as_str(), ids.1.as_str());
        let epoch = crate::observations::quota_epoch_for_binding(&snapshot, &config, "p", scope);
        assert!(
            crate::observations::test_fail_quota_denial(
                &store,
                &config,
                "p",
                scope,
                &epoch,
                &crate::provider_integration::QuotaDenial {
                    window: Some("monthly".into())
                }
            )
            .is_err()
        );
        let saved =
            crate::routing::explain(&store, &config, "dynamic", "chat-completions", None).unwrap();
        assert_eq!(saved["selection"]["provider"], "p");
        let mut listener = control_transport::Listener::bind(&store).await.unwrap();
        let daemon = Arc::new(Mutex::new(daemon));
        let server = tokio::spawn(async move {
            loop {
                let stream = listener.accept().await.unwrap();
                serve_control(daemon.clone(), stream).await.unwrap();
            }
        });
        let status = tokio::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("service::daemon::tests::independent_commands_use_daemon_pending_quota")
            .arg("--nocapture")
            .env(CHILD, directory.path())
            .status()
            .await
            .unwrap();
        assert!(status.success());
        assert_eq!(
            crate::observations::quota_status(&store, &config, "p", true).unwrap()["state"],
            "manually_resumed"
        );
        server.abort();
    }

    #[tokio::test]
    async fn loaded_advice_retains_accepted_metadata_without_an_inference_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().join("state"));
        store
            .write_raw(
                "tmax.toml",
                toml::to_string(&Config::empty()).unwrap().as_bytes(),
            )
            .unwrap();
        let accepted = crate::catalog::Snapshot {
            revision: "loaded-metadata".into(),
            ..Default::default()
        };
        store
            .write_json("catalog/accepted.json", &accepted)
            .unwrap();
        let runtime = Runtime::new(store.clone(), "advice".into()).unwrap();
        let mut daemon = Daemon {
            store: store.clone(),
            process: "advice".into(),
            runtime,
            inference: None,
            web: None,
            loaded: None,
            loaded_metadata: None,
            key_state: "absent".into(),
            shutdown: Arc::new(Shutdown::new()),
        };
        daemon.activate(None).await.unwrap();
        assert!(daemon.runtime.snapshot.read().unwrap().is_none());
        assert_eq!(
            daemon.loaded_metadata.as_ref().unwrap().revision,
            "loaded-metadata"
        );
        store
            .write_json(
                "catalog/accepted.json",
                &crate::catalog::Snapshot {
                    revision: "pending-metadata".into(),
                    ..accepted
                },
            )
            .unwrap();
        assert_eq!(
            daemon.loaded_metadata.as_ref().unwrap().revision,
            "loaded-metadata"
        );
        daemon.activate(None).await.unwrap();
        assert_eq!(
            daemon.loaded_metadata.as_ref().unwrap().revision,
            "pending-metadata"
        );
    }
    #[tokio::test]
    async fn status_view_exposes_aggregated_failures_without_starting_a_daemon() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().join("state"));
        let runtime = Runtime::new(store.clone(), "failures-view".into()).unwrap();
        let daemon = Daemon {
            store,
            process: "failures-view".into(),
            runtime,
            inference: None,
            web: None,
            loaded: None,
            loaded_metadata: None,
            key_state: "absent".into(),
            shutdown: Arc::new(Shutdown::new()),
        };
        let view = daemon.view();
        assert_eq!(view["failures"]["state"], "available");
        assert_eq!(view["failures"]["groups"], json!([]));
        assert!(view["failures"]["stale_shared_key"].is_null());

        let mut record = daemon.runtime.history.begin();
        record.outcome = "rejected".into();
        record.stage = "shared_key_authentication".into();
        record.reason_code = Some("invalid_api_key".into());
        daemon.runtime.history.update(record);

        let view = daemon.view();
        assert_eq!(
            view["failures"]["groups"][0]["stage"],
            "shared_key_authentication"
        );
        assert_eq!(view["failures"]["stale_shared_key"]["count"], 1);
        assert_eq!(view["failures"]["repeated"], 0);
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn windows_web_stop_releases_listener_before_draining_its_response() {
        let owner = Arc::new(Shutdown::new());
        let entered = Arc::new(Notify::new());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (listener, closed) = windows_web::Listener::new(listener);
        let (shutdown, mut cancelled) = watch::channel(false);
        let handler_owner = owner.clone();
        let handler_entered = entered.clone();
        let router = Router::new().route(
            "/",
            axum::routing::get(move || {
                let owner = handler_owner.clone();
                let entered = handler_entered.clone();
                async move {
                    entered.notify_one();
                    owner.wait_endpoints_drained().await.unwrap();
                    "completed"
                }
            }),
        );
        let task = tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move {
                    let _ = cancelled.changed().await;
                })
                .await
                .unwrap();
        });
        let surface = Surface {
            address,
            shutdown,
            task,
            listener_closed: Some(closed),
        };
        let request = tokio::spawn(async move {
            reqwest::Client::builder()
                .no_proxy()
                .build()
                .unwrap()
                .get(format!("http://{address}"))
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap()
        });
        entered.notified().await;
        surface.stop_web(&owner).await.unwrap();
        let replacement = TcpListener::bind(address).await.unwrap();
        assert!(!owner.web_tasks.lock().unwrap()[0].is_finished());
        let _ = owner.endpoints_drained.send_replace(Some(Ok(())));
        assert_eq!(request.await.unwrap(), "completed");
        let tasks = std::mem::take(&mut *owner.web_tasks.lock().unwrap());
        for task in tasks {
            task.await.unwrap();
        }
        drop(replacement);
    }
    #[tokio::test]
    async fn repeated_start_reuses_actual_listener_without_reading_pending_config() {
        let temporary = tempfile::tempdir().unwrap();
        let store = Store::at(temporary.path().into());
        let reserved = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let listen = reserved.local_addr().unwrap().to_string();
        drop(reserved);
        let reference = crate::secrets::put(&store, "gateway", b"test-shared-gateway-key").unwrap();
        let mut config = Config::empty();
        config.gateway = Some(crate::config::Gateway {
            listen,
            key_ref: reference,
            autostart: false,
        });
        store
            .write_raw("tmax.toml", toml::to_string(&config).unwrap().as_bytes())
            .unwrap();
        let runtime = Runtime::new(store.clone(), "reuse".into()).unwrap();
        let mut daemon = Daemon {
            store: store.clone(),
            process: "reuse".into(),
            runtime,
            inference: None,
            web: None,
            loaded: None,
            loaded_metadata: None,
            key_state: "absent".into(),
            shutdown: Arc::new(Shutdown::new()),
        };
        let first = daemon.start_inference(None).await.unwrap();
        assert_eq!(first["gateway"]["ready"], true);
        store
            .write_raw("tmax.toml", b"invalid pending configuration")
            .unwrap();
        let repeated = daemon.start_inference(None).await.unwrap();
        assert_eq!(repeated["lifecycle"]["action"], "reused");
        assert_eq!(repeated["_code"], "daemon_reused");
        assert_eq!(
            repeated["gateway"]["config_revision"],
            first["gateway"]["config_revision"]
        );
        daemon.runtime.stop();
        daemon.inference.take().unwrap().stop().await;
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn final_force_stop_releases_ownership_before_reply_and_immediate_restart() {
        async fn ready(store: &Store) -> Value {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    // Only initial creation may still be absent. An unidentified or
                    // incompatible endpoint is a failure, never a retry condition.
                    if let Some(value) = rpc(store, "status", None, None).await.unwrap() {
                        return value;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap()
        }
        fn request(action: &str) -> Request {
            Request {
                command: vec!["gateway".into(), action.into()],
                operands: Vec::new(),
                arguments: Default::default(),
                dry_run: false,
                if_revision: None,
            }
        }
        let temporary = tempfile::tempdir().unwrap();
        let store = Store::at(temporary.path().into());
        let reserved = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let listen = reserved.local_addr().unwrap();
        drop(reserved);
        let reference = crate::secrets::put(&store, "gateway", b"stop-barrier-test-key").unwrap();
        let mut config = Config::empty();
        config.gateway = Some(crate::config::Gateway {
            listen: listen.to_string(),
            key_ref: reference,
            autostart: false,
        });
        store
            .write_raw("tmax.toml", toml::to_string(&config).unwrap().as_bytes())
            .unwrap();
        let owner_store = store.clone();
        let ownership = store.try_lock("daemon-owner").unwrap().unwrap();
        let first_owner = tokio::spawn(run_owned(owner_store, ownership, None));
        let first = ready(&store).await;
        let started = rpc(&store, "control", Some(request("start")), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(started["gateway"]["ready"], true);
        let mut active = tokio::net::TcpStream::connect(listen).await.unwrap();
        active.write_all(b"POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer stop-barrier-test-key\r\nContent-Type: application/json\r\nContent-Length: 1024\r\n\r\n{").await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if rpc(&store, "status", None, None).await.unwrap().unwrap()["active_requests"] == 1
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let stopped = rpc(&store, "control", Some(request("stop")), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stopped["interrupted_requests"], 1);
        assert_eq!(stopped["shutdown"]["ownership_released"], true);
        assert_eq!(stopped["daemon"]["discovery_state"], "absent");
        // These assertions are immediate: no sleep, discovery retry, or process
        // exit polling may hide a premature stop acknowledgement.
        #[cfg(unix)]
        assert!(!socket_path(&store).exists());
        assert!(rpc(&store, "status", None, None).await.unwrap().is_none());
        let ownership = store
            .try_lock("daemon-owner")
            .unwrap()
            .expect("stop reply must release owner lock");
        let second_owner = tokio::spawn(run_owned(store.clone(), ownership, None));
        let second = ready(&store).await;
        assert_ne!(
            first["daemon"]["identity"]["process_instance"],
            second["daemon"]["identity"]["process_instance"]
        );
        let restarted = rpc(&store, "control", Some(request("start")), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restarted["gateway"]["ready"], true);
        let stopped_again = rpc(&store, "control", Some(request("stop")), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stopped_again["shutdown"]["ownership_released"], true);
        drop(active);
        tokio::time::timeout(Duration::from_secs(5), first_owner)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), second_owner)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }
}
