//! `opencode serve` reached through an executor's bridge instead of an HTTP address: one `session_open` of the opencode driver on the configured
//! executor, a request out as a line and its answer back as a line, the server's events fanned out to the streams that ask for them.

use async_trait::async_trait;
use futures_util::StreamExt;
use rca_cli_driver::application::ports::Link;
use rca_cli_driver::domain::opencode::{self as oc, Inbound};
use rca_cli_driver::domain::Driver;
use rca_exec_channel::Registry;
use rca_group_agent::host::{AtWorkspace, CliLauncher};
use remote_chat_agent_core::application::ports::{DataStream, Opencode, Reply};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, oneshot, Mutex as AsyncMutex};

const READY_TIMEOUT: Duration = Duration::from_secs(90);
const EVENT_BACKLOG: usize = 1024;

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<(u16, String)>>>>;

struct Connection {
    send: Arc<dyn Fn(String) -> bool + Send + Sync>,
    pending: Pending,
    events: broadcast::Sender<String>,
    alive: Arc<std::sync::atomic::AtomicBool>,
    next: AtomicU64,
}

pub struct ExecOpencode {
    executors: std::sync::OnceLock<Arc<Registry>>,
    workspace: Option<String>,
    launcher: Arc<dyn CliLauncher>,
    connection: AsyncMutex<Option<Arc<Connection>>>,
}

impl ExecOpencode {
    /// `workspace` names the executor's workspace that answers; none is an ask that fails until one is configured.
    pub fn new(workspace: Option<String>) -> ExecOpencode {
        ExecOpencode::launched_by(workspace, Arc::new(AtWorkspace))
    }

    /// The same over another launcher, for a flow that scripts the server.
    pub fn launched_by(workspace: Option<String>, launcher: Arc<dyn CliLauncher>) -> ExecOpencode {
        ExecOpencode { executors: std::sync::OnceLock::new(), workspace, launcher, connection: AsyncMutex::new(None) }
    }

    /// The registry the executors connect to, known once the agent API is built.
    pub fn bind(&self, executors: Arc<Registry>) {
        let _ = self.executors.set(executors);
    }

    async fn connect(&self) -> Result<Arc<Connection>, String> {
        let mut held = self.connection.lock().await;
        if let Some(connection) = held.as_ref().filter(|c| c.alive.load(Ordering::SeqCst)) {
            return Ok(Arc::clone(connection));
        }
        let workspace = self.workspace.as_deref().ok_or("no executor is configured for the service's own model calls (set RCA_ASK_EXECUTOR to a workspace id)")?;
        let channel = self.executors.get().and_then(|executors| executors.get(workspace)).ok_or_else(|| format!("the executor of workspace {workspace} is not connected"))?;
        let Link { running, send, .. } = self.launcher.linker(&channel).open(Driver::Opencode, Path::new("."), &[]).await?;
        let pending: Pending = Arc::default();
        let (events, _) = broadcast::channel(EVENT_BACKLOG);
        let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (ready_tx, ready_rx) = oneshot::channel::<()>();
        let (table, fan, flag) = (Arc::clone(&pending), events.clone(), Arc::clone(&alive));
        tokio::spawn(async move {
            let mut lines = running.lines;
            let mut ready = Some(ready_tx);
            while let Some(line) = lines.next().await {
                match oc::parse(&line) {
                    Inbound::Ready => {
                        if let Some(ready) = ready.take() {
                            let _ = ready.send(());
                        }
                    }
                    Inbound::Response { id, status, body } => {
                        let waiter = table.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
                        if let Some(waiter) = waiter {
                            let _ = waiter.send((status, body));
                        }
                    }
                    Inbound::Event { kind, properties } => {
                        let _ = fan.send(serde_json::json!({"type": kind, "properties": properties}).to_string());
                    }
                    Inbound::Closed(_) | Inbound::Other => {}
                }
            }
            flag.store(false, Ordering::SeqCst);
            table.lock().unwrap_or_else(|p| p.into_inner()).clear();
        });
        tokio::time::timeout(READY_TIMEOUT, ready_rx).await.map_err(|_| "the opencode server did not become ready in time".to_string())?.map_err(|_| "the opencode session ended before it was ready".to_string())?;
        let connection = Arc::new(Connection { send, pending, events, alive, next: AtomicU64::new(1) });
        *held = Some(Arc::clone(&connection));
        Ok(connection)
    }
}

#[cfg(all(debug_assertions, unix))]
fn private_request(root: &Path, filename: &str, body: &Value) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let info = root.symlink_metadata()?;
    if !info.is_dir() || info.permissions().mode() & 0o077 != 0 {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let file = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(root.join(filename))?;
    serde_json::to_writer(file, body)?;
    Ok(())
}

#[cfg(all(test, debug_assertions, unix))]
#[test]
fn given_a_private_replay_when_capturing_a_request_then_only_the_owner_can_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let body = serde_json::json!({"parts":[{"type":"text","text":"read me"}]});
    let save = || private_request(root, "example.json", &body);
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(save().unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700)).unwrap();
    save().unwrap();
    let path = root.join("example.json");
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(path).unwrap()).unwrap(), body);
    assert_eq!(save().unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
}

#[async_trait]
impl Opencode for ExecOpencode {
    #[cfg(all(debug_assertions, unix))]
    fn record_reader_request(&self, body: &Value) -> Option<String> {
        let directory = std::env::var_os("RCA_PRIVATE_REPLAY_DIR")?;
        let root = Path::new(&directory);
        if !root.is_absolute() {
            return None;
        }
        let id = uuid::Uuid::new_v4().to_string();
        let filename = format!("{id}.json");
        let body = body.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(error) = private_request(Path::new(&directory), &filename, &body) {
                tracing::warn!(event = "reader.private_request_failed", kind = ?error.kind());
            }
        });
        Some(id)
    }

    async fn request(&self, method: &str, path: &str, body: Option<&Value>, timeout: Duration) -> Result<Reply, String> {
        let connection = self.connect().await?;
        let id = connection.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        connection.pending.lock().unwrap_or_else(|p| p.into_inner()).insert(id, tx);
        if !(connection.send)(oc::request(id, method, path, body)) {
            connection.pending.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            return Err("the opencode session is gone".into());
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok((0, why))) => Err(why),
            Ok(Ok((status, body))) => Ok(Reply { status, body: body.into_bytes() }),
            Ok(Err(_)) => Err("the opencode session ended before it answered".into()),
            Err(_) => {
                connection.pending.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
                Err(format!("{method} {path} timed out"))
            }
        }
    }

    async fn open_stream(&self, _path: &str) -> Result<DataStream, String> {
        let connection = self.connect().await?;
        let receiver = connection.events.subscribe();
        let stream = tokio_stream::wrappers::BroadcastStream::new(receiver).map(|item| item.map_err(|e| e.to_string()));
        Ok(stream.boxed())
    }
}
