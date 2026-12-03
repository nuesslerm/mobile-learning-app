//! The write path of the state groups: every write goes through the hub, so the change log of a scope sees exactly the writes the store kept.
use crate::application::ports::StateStore;
use crate::domain::change_log::{ChangeLog, Since, KEEP};
use agent_api_state::watch::SubscribeResult;
use serde_json::{Map, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::watch;

/// A subscription as opened: what to answer, where the stream continues from, and the wake-ups of the scope.
pub(crate) struct Opened {
    pub result: SubscribeResult,
    pub from: u64,
    pub changes: watch::Receiver<u64>,
}

pub struct StateHub {
    store: Arc<dyn StateStore>,
    log: Mutex<ChangeLog>,
}

impl StateHub {
    pub fn new(store: Arc<dyn StateStore>) -> StateHub {
        let micros = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
        StateHub::starting_at(store, KEEP, micros)
    }

    /// A hub whose streams count on from `base`, which must exceed every `seq` an earlier run of the service gave out.
    pub fn from_base(store: Arc<dyn StateStore>, base: u64) -> StateHub {
        StateHub::starting_at(store, KEEP, base)
    }

    /// A hub that keeps `keep` events per scope.
    pub fn keeping(store: Arc<dyn StateStore>, keep: usize) -> StateHub {
        StateHub::starting_at(store, keep, 0)
    }

    pub fn starting_at(store: Arc<dyn StateStore>, keep: usize, base: u64) -> StateHub {
        StateHub { store, log: Mutex::new(ChangeLog::new(keep, base)) }
    }

    fn log(&self) -> MutexGuard<'_, ChangeLog> {
        self.log.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn get(&self, scope: &str, key: &str) -> Option<Value> {
        self.store.get(scope, key)
    }

    /// Keeps the value and, only when the store kept it, numbers its change on the scope's stream.
    pub(crate) fn set(&self, scope: &str, key: &str, value: Value) -> Result<(), String> {
        let mut log = self.log();
        self.write_locked(&mut log, scope, key, value)
    }

    pub(crate) fn compare_and_set(&self, scope: &str, key: &str, expected: &Value, next: Value) -> Result<Value, String> {
        let mut log = self.log();
        let current = self.store.get(scope, key).unwrap_or(Value::Null);
        if &current != expected {
            return Ok(serde_json::json!({"applied": false, "value": current}));
        }
        if current != next {
            self.write_locked(&mut log, scope, key, next)?;
        }
        Ok(serde_json::json!({"applied": true}))
    }

    fn write_locked(&self, log: &mut ChangeLog, scope: &str, key: &str, value: Value) -> Result<(), String> {
        self.store.set(scope, key, value.clone())?;
        log.record(scope, key, &value);
        Ok(())
    }

    /// A caller that must start over, or has no `after_seq`, gets the scope's values; a caller that resumes gets none, its missed events follow.
    pub(crate) fn open(&self, scope: &str, after_seq: Option<u64>) -> Opened {
        let mut log = self.log();
        let position = log.open(scope, after_seq);
        let values = if position.resumed { Map::new() } else { self.store.scope(scope) };
        Opened { result: SubscribeResult { scope: scope.to_string(), values, seq: position.seq, reset: position.reset }, from: position.from, changes: position.changes }
    }

    pub(crate) fn since(&self, scope: &str, after: u64) -> Since {
        self.log().since(scope, after)
    }
}
