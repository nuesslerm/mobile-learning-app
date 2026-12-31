use crate::application::refusal::Refused;
use rca_exec_channel::remote::ExecutorChannel;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;
use tokio::task::AbortHandle;

pub(crate) struct Entry {
    pub clone: String,
    pub state: &'static str,
    pub repo: String,
    pub detail: Value,
}

#[derive(Default)]
struct Log {
    entries: Vec<Entry>,
    running: HashMap<String, AbortHandle>,
}

/// The clones of each workspace: one numbered log of state changes, which a subscriber replays and then follows. The log is the service's own
/// memory of a request it made; the clone itself is the executor's process, cancelled by dropping the request.
pub struct Clones {
    logs: Mutex<HashMap<String, Log>>,
    changed: watch::Sender<u64>,
    next: AtomicU64,
}

impl Default for Clones {
    fn default() -> Self {
        Self { logs: Mutex::default(), changed: watch::channel(0).0, next: AtomicU64::new(1) }
    }
}

impl Clones {
    fn log<R>(&self, workspace: &str, f: impl FnOnce(&mut Log) -> R) -> R {
        let mut logs = self.logs.lock().unwrap_or_else(|p| p.into_inner());
        f(logs.entry(workspace.to_string()).or_default())
    }

    fn push(&self, workspace: &str, clone: &str, state: &'static str, repo: &str, detail: Value) {
        self.log(workspace, |log| log.entries.push(Entry { clone: clone.into(), state, repo: repo.into(), detail }));
        self.changed.send_modify(|n| *n += 1);
    }

    pub(crate) fn latest(&self, workspace: &str, clone: &str) -> Option<Value> {
        self.log(workspace, |log| log.entries.iter().rev().find(|e| e.clone == clone).map(|e| json!({"workspace": workspace, "clone": e.clone, "repo": e.repo, "state": e.state, "detail": e.detail})))
    }

    /// Records `running` and starts the executor's clone; its end is the next entry unless a cancel came first.
    pub(crate) fn start(self: &Arc<Self>, workspace: &str, channel: Arc<dyn ExecutorChannel>, args: Value, repo: String) -> String {
        let id = format!("c{}", self.next.fetch_add(1, Ordering::SeqCst));
        self.push(workspace, &id, "running", &repo, json!({}));
        let (me, ws, clone) = (self.clone(), workspace.to_string(), id.clone());
        // Spawned under the log's lock: the task's own end takes it, so it cannot look for its handle before the handle is there.
        self.log(workspace, |log| {
            let task = tokio::spawn(async move {
                let outcome = channel.call(exec_hosted::REPO_CLONE, args).await;
                let still_running = me.log(&ws, |log| log.running.remove(&clone).is_some());
                if !still_running {
                    return;
                }
                match outcome {
                    Ok(done) => me.push(&ws, &clone, "done", &repo, json!({"path": done.result["path"]})),
                    Err(e) => me.push(&ws, &clone, "failed", &repo, json!({"message": Refused::from(e).message})),
                }
            });
            log.running.insert(id.clone(), task.abort_handle());
        });
        id
    }

    /// `Some(true)` when a running clone was stopped, `Some(false)` when it had ended already, `None` when no clone has the id.
    pub(crate) fn cancel(&self, workspace: &str, clone: &str) -> Option<bool> {
        let known = self.log(workspace, |log| log.entries.iter().any(|e| e.clone == clone));
        if !known {
            return None;
        }
        let handle = self.log(workspace, |log| log.running.remove(clone));
        let repo = self.latest(workspace, clone).map(|l| l["repo"].as_str().unwrap_or_default().to_string()).unwrap_or_default();
        match handle {
            Some(handle) => {
                handle.abort();
                self.push(workspace, clone, "cancelled", &repo, json!({"message": "cancelled"}));
                Some(true)
            }
            None => Some(false),
        }
    }

    /// Wakes with every entry of any log.
    pub(crate) fn changed(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    pub(crate) fn since(&self, workspace: &str, seen: u64) -> Vec<(u64, Entry)> {
        self.log(workspace, |log| log.entries.iter().enumerate().skip(seen as usize).map(|(i, e)| (i as u64 + 1, Entry { clone: e.clone.clone(), state: e.state, repo: e.repo.clone(), detail: e.detail.clone() })).collect())
    }
}
