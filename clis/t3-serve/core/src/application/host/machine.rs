//! The machine and the database t3 serve runs on, and the agent sessions found there.
use crate::application::core::Core;
use crate::application::failure::QueryFailure;
use crate::application::ports::Op;
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;
use t3_contracts::wire;
use t3_contracts::time::iso;
use use_case::blocking::{Handler, Message};

/// How often the database is looked at for the storage stream.
const STORAGE_LOOK: Duration = Duration::from_secs(5);

/// What the storage stream last told the phone.
pub struct StorageFold {
    told: Value,
}

/// `server.getHostResources`: the machine t3 serve runs on.
pub struct ReadHostResources;

impl Message for ReadHostResources {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadHostResources> for Core {
    fn handle(&mut self, ReadHostResources: ReadHostResources) -> Result<Value, QueryFailure> {
        let sample = self.0.host.sample().map_err(|detail| QueryFailure::Error(wire::host_error(&detail)))?;
        Ok(json!({
            "sampledAt": self.now_ms().max(0), "cpuUtilization": sample.cpu_utilization, "cpuCount": sample.cpu_count,
            "availableMemoryBytes": sample.available_memory_bytes, "totalMemoryBytes": sample.total_memory_bytes,
        }))
    }
}

/// `agentSessions.scan`: the projects the sessions of the CLIs on the executor's host were run in, found by the agent API's `sessions.list`.
pub struct ScanAgentSessions;

impl Message for ScanAgentSessions {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<ScanAgentSessions> for Core {
    fn handle(&mut self, ScanAgentSessions: ScanAgentSessions) -> Result<Value, Infallible> {
        let scanned_at = iso(self.now_ms());
        Ok(match self.agent().run(&Op::Catalog { method: "sessions.list", params: json!({"limit": 500}) }) {
            Ok(found) => self.session_candidates(found["sessions"].as_array().map(Vec::as_slice).unwrap_or_default(), scanned_at),
            Err(e) => {
                self.log("agent.sessions.scan.failed", &[("error", e.message())]);
                json!({"candidates": [], "scannedAt": scanned_at})
            }
        })
    }
}

pub struct FollowStorage;

impl Message for FollowStorage {
    type Output = (StorageFold, Value);
    type Error = Infallible;
}

impl Handler<FollowStorage> for Core {
    fn handle(&mut self, FollowStorage: FollowStorage) -> Result<(StorageFold, Value), Infallible> {
        let first = self.storage_status();
        Ok((StorageFold { told: first.clone() }, first))
    }
}

/// `GET /.well-known/t3/environment`: who this server is.
pub struct DescribeServer;

impl Message for DescribeServer {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<DescribeServer> for Core {
    fn handle(&mut self, DescribeServer: DescribeServer) -> Result<Value, Infallible> {
        Ok(self.descriptor())
    }
}

impl Core {
    /// `server.getDatabaseStorage`: how big t3 serve's own database is and how much of it a vacuum would give back; null when it cannot be read.
    fn storage_status(&self) -> Value {
        match self.0.storage.sample() {
            Ok(s) => json!({"databaseBytes": s.database_bytes, "reclaimableBytes": s.reclaimable_bytes, "canReclaim": s.incremental_vacuum && s.reclaimable_bytes > 0, "incrementalVacuumEnabled": s.incremental_vacuum, "compactCommand": format!("sqlite3 {} VACUUM", s.path)}),
            Err(e) => {
                self.log("storage.unreadable", &[("message", e)]);
                Value::Null
            }
        }
    }

    /// What a clean-up of the storage t3 keeps outside its database reports: this server keeps none (no archive of attachments, logs or
    /// worktrees of its own that a sweep could remove), so every clean-up finds nothing to remove, keep or fail.
    fn storage_cleanup_report(&self, trigger: &str) -> Value {
        let now = iso(self.now_ms());
        json!({"trigger": trigger, "startedAt": now, "finishedAt": now, "bytesFreed": 0, "omittedCount": 0, "counts": {"removed": 0, "kept": 0, "failed": 0}, "entries": []})
    }

    /// `server.runStorageCleanup`: a manual clean-up, which finds nothing.
    pub(crate) fn run_storage_cleanup(&self) -> Value {
        self.storage_cleanup_report("manual")
    }

    /// `server.getStorageCleanupReport`: the report of the last clean-up the stream opens with; no sweep ever found anything.
    pub(crate) fn storage_cleanup_stream(&self) -> Vec<Value> {
        vec![self.storage_cleanup_report("automatic")]
    }

    /// `cloud.getRelayClientStatus`: the relay client is not installed on this server, and `version` is the one the pin installs.
    pub(crate) fn relay_client_status(&self) -> Value {
        json!({"status": "missing", "version": wire::RELAY_CLIENT_VERSION})
    }

    /// `server.signalProcess`: no process identity is ever listed by this server, so none the phone selected still matches.
    pub(crate) fn signal_process(&self, payload: &Value) -> Value {
        let (pid, signal) = (payload["pid"].clone(), payload["signal"].clone());
        json!({"pid": pid, "signal": signal, "signaled": false, "message": {"_tag": "Some", "value": format!("Process {pid} no longer matches the selected process identity.")}})
    }

    /// Looks at the database every `STORAGE_LOOK` and sends its status when it changed, until the app's stream is gone or `stop` is set.
    pub(crate) fn follow_storage(&self, mut fold: StorageFold, id: Value, to: Sender<(Value, Value)>, stop: Arc<AtomicBool>) {
        let svc = self.clone();
        std::thread::spawn(move || {
            // The database has no change event: it is looked at again when the stream has not ended within STORAGE_LOOK.
            while !svc.waiter().wait("the storage stream ends", STORAGE_LOOK, &mut || stop.load(Ordering::SeqCst)) {
                let now = svc.storage_status();
                if now != fold.told {
                    if to.send((id.clone(), now.clone())).is_err() {
                        return;
                    }
                    fold.told = now;
                }
            }
        });
    }
}
