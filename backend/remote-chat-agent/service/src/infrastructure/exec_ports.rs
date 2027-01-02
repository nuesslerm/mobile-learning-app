//! The files and commands of the service's own model calls, done at the executor named by `RCA_ASK_EXECUTOR`: the staging directory, the attached files
//! and the diff stat of a ladder run are where opencode there can see them. A path is an absolute one inside the executor's workspace root (the
//! executor confines it) or one relative to that root.

use async_trait::async_trait;
use base64::Engine;
use exec_fs::{ChunkResult, EntryKind, ListResult, StatResult};
use rca_exec_channel::{Registry, remote::ExecutorChannel};
use remote_chat_agent_core::application::ports::{Commands, ExecError, Output, WorkspaceFiles};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::runtime::Handle;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(120);

/// The executor that answers, known once the agent API is built.
pub struct AskExecutor {
    workspace: String,
    executors: OnceLock<Arc<Registry>>,
}

impl AskExecutor {
    pub fn new(workspace: String) -> Arc<AskExecutor> {
        Arc::new(AskExecutor { workspace, executors: OnceLock::new() })
    }

    pub fn bind(&self, executors: Arc<Registry>) {
        let _ = self.executors.set(executors);
    }

    pub fn workspace(&self) -> &str {
        &self.workspace
    }

    pub(super) fn channel(&self) -> Result<Arc<dyn ExecutorChannel>, String> {
        let registry = self.executors.get().ok_or("the agent API is not built yet")?;
        registry.get(&self.workspace).ok_or_else(|| format!("the executor of workspace {} is not connected", self.workspace))
    }

    async fn call<T: DeserializeOwned>(&self, action: &str, args: Value) -> Result<T, String> {
        let channel = self.channel()?;
        let answered = channel.call(action, args).await.map_err(|e| format!("{action}: {e:?}"))?;
        serde_json::from_value(answered.result).map_err(|e| format!("{action}: {e}"))
    }
}

/// `WorkspaceFiles` at the executor. Its calls block, so a run that makes them is on a blocking thread, as the ladder's run is.
pub struct ExecFiles {
    at: Arc<AskExecutor>,
    runtime: Handle,
}

impl ExecFiles {
    pub fn new(at: Arc<AskExecutor>, runtime: Handle) -> ExecFiles {
        ExecFiles { at, runtime }
    }

    fn call<T: DeserializeOwned>(&self, action: &str, args: Value) -> Result<T, String> {
        self.runtime.block_on(self.at.call(action, args))
    }

    fn stat(&self, path: &Path) -> Option<StatResult> {
        self.call(exec_fs::STAT, json!({"path": text(path)})).ok()
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

impl WorkspaceFiles for ExecFiles {
    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        self.stat(path).map(|_| path.to_path_buf())
    }

    fn exists(&self, path: &Path) -> bool {
        self.stat(path).is_some()
    }

    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        loop {
            let chunk: ChunkResult = self.call(exec_fs::READ_CHUNK, json!({"path": text(path), "offset": bytes.len()})).ok()?;
            bytes.extend(base64::engine::general_purpose::STANDARD.decode(&chunk.data).ok()?);
            if chunk.eof || chunk.bytes == 0 {
                return Some(bytes);
            }
        }
    }

    fn create_dir(&self, path: &Path) -> Result<(), String> {
        self.call::<Value>(exec_fs::MAKE_DIR, json!({"path": text(path), "parents": true})).map(drop)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        self.call::<Value>(exec_fs::WRITE_BYTES, json!({"path": text(path), "data": b64(bytes)})).map(drop)
    }

    fn append(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        self.call::<Value>(exec_fs::APPEND_FILE, json!({"path": text(path), "data": b64(bytes)})).map(drop)
    }

    fn remove(&self, path: &Path) {
        let _ = self.call::<Value>(exec_fs::REMOVE_PATH, json!({"path": text(path)}));
    }

    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        let listed: Result<ListResult, String> = self.call(exec_fs::LIST_DIR, json!({"path": text(dir)}));
        listed.map(|l| l.entries.into_iter().map(|e| dir.join(e.name)).collect()).unwrap_or_default()
    }

    fn files_under(&self, dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let listed: Result<ListResult, String> = self.call(exec_fs::LIST_DIR, json!({"path": text(dir)}));
        let Ok(listed) = listed else { return Vec::new() };
        let mut found = Vec::new();
        for entry in listed.entries {
            let path = dir.join(&entry.name);
            match entry.kind {
                EntryKind::File => found.extend(self.read(&path).map(|bytes| (path, bytes))),
                EntryKind::Dir => found.extend(self.files_under(&path)),
            }
        }
        found
    }

    fn age(&self, path: &Path) -> Option<Duration> {
        let modified = self.stat(path)?.modified_ms;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
        Some(Duration::from_millis(now.saturating_sub(modified)))
    }

    fn temp_dir(&self, base: &Path, prefix: &str) -> Result<PathBuf, String> {
        let dir = base.join(format!("{prefix}{}", uuid::Uuid::new_v4().simple()));
        self.create_dir(&dir)?;
        Ok(dir)
    }
}

/// `Commands` at the executor: the program and its arguments as one shell command in `cwd`.
pub struct ExecCommands {
    at: Arc<AskExecutor>,
}

impl ExecCommands {
    pub fn new(at: Arc<AskExecutor>) -> ExecCommands {
        ExecCommands { at }
    }
}

fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

#[async_trait]
impl Commands for ExecCommands {
    async fn run(&self, program: &str, args: &[&str], cwd: Option<&Path>, timeout: Option<Duration>) -> Result<Output, ExecError> {
        let command = std::iter::once(program).chain(args.iter().copied()).map(quoted).collect::<Vec<_>>().join(" ");
        let mut request = json!({"command": command, "timeout_ms": timeout.unwrap_or(COMMAND_TIMEOUT).as_millis() as u64});
        if let Some(cwd) = cwd {
            request["cwd"] = json!(text(cwd));
        }
        let channel = self.at.channel().map_err(|why| ExecError::not_started(program, &why))?;
        let answered = channel.call(exec_proc::RUN_COMMAND, request).await.map_err(|e| ExecError::not_started(program, &format!("{e:?}")))?;
        let result: exec_proc::RunResult = serde_json::from_value(answered.result).map_err(|e| ExecError::not_started(program, &e.to_string()))?;
        if result.timed_out {
            return Err(ExecError::timed_out(program, args, answered.output, String::new()));
        }
        if result.exit_code != 0 {
            return Err(ExecError::failed(program, args, String::new(), answered.output));
        }
        Ok(Output { stdout: answered.output })
    }
}
