//! Doubles of the service's ports for the tests of `rca-service` (feature `testing`).

use crate::application::ports::environment::Environment;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// The environment as a map: what a test sets is all the service sees, and nothing is shared with another test of the process.
pub struct MapEnv {
    vars: Mutex<HashMap<String, String>>,
    home: PathBuf,
    cwd: Option<PathBuf>,
    temp: PathBuf,
}

impl MapEnv {
    pub fn new(home: PathBuf, cwd: Option<PathBuf>, temp: PathBuf) -> Self {
        Self { vars: Mutex::new(HashMap::new()), home, cwd, temp }
    }

    pub fn set(&self, name: &str, value: &str) {
        self.vars.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_string(), value.to_string());
    }

    pub fn unset(&self, name: &str) {
        self.vars.lock().unwrap_or_else(|e| e.into_inner()).remove(name);
    }

    /// Every variable set in this map.
    pub fn all(&self) -> Vec<(String, String)> {
        self.vars.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }
}

impl Environment for MapEnv {
    fn var(&self, name: &str) -> Option<String> {
        self.vars.lock().unwrap_or_else(|e| e.into_inner()).get(name).cloned()
    }

    fn current_dir(&self) -> Option<PathBuf> {
        self.cwd.clone()
    }

    fn home_dir(&self) -> PathBuf {
        self.home.clone()
    }

    fn temp_dir(&self) -> PathBuf {
        self.temp.clone()
    }
}

#[cfg(test)]
pub const TEST_CLOCK: fn() -> tokio::time::Instant = tokio::time::Instant::now;

pub mod reader {
    use crate::application::ports::generation::Generation;
    use crate::application::problems::{models::Models, Problems};
    use crate::domain::problem::Capture;
    use rca_group_agent::testing::MemoryThreads;
    use rca_group_state::testing::MemoryStore;
    use serde_json::Value;
    use std::sync::Arc;

    pub fn session(provider: Arc<dyn Generation>, primary: String) -> Result<Arc<Problems>, String> {
        Problems::new(
            Arc::new(MemoryThreads::default()),
            Arc::new(MemoryStore::default()),
            Models { provider, primary, fallback: None, now: tokio::time::Instant::now, share_task: false },
            "reader-experiment".into(),
        )
    }

    pub fn task(owner: &Arc<Problems>, entry: &crate::domain::problem::Answer, prior: Option<&crate::domain::problem::Answer>) -> crate::application::ports::generation::Task {
        owner.recorded_task(entry, prior)
    }

    pub async fn submit(owner: &Arc<Problems>, capture: Capture, mut emit: impl FnMut(&serde_json::Map<String, Value>)) -> Result<Value, String> {
        let mut events = owner.changes();
        let receipt = owner.capture(capture)?;
        loop {
            let event = events.recv().await.map_err(|e| e.to_string())?;
            if event.kind == "problem.delta" { emit(&event.data); }
            let Some(answer) = event.data.get("answer") else { continue };
            if event.kind == "problem.answer" && answer["id"] == receipt["id"] && answer["status"] != "working" {
                return Ok(answer.clone());
            }
        }
    }
}
