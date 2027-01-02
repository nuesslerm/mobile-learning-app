use super::executor::{read, relay, routed};
use super::ports::{Clock, Refusal};
use crate::domain::table;
use agent_api_catalog::{DetectParams, DetectResult, DetectedAgent, DetectedTool, DRIVERS, TOOLS};
use rca_exec_channel::Executors;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use use_case::{Handler, Message};

/// How long a detection is kept: the CLIs of an executor change when a person installs one, not between two screens.
pub const DETECTION_TTL_MS: u64 = 30_000;

/// Asks an executor which agent CLIs and tools it has; an answer is kept for `DETECTION_TTL_MS`.
pub struct DetectAgents(pub DetectParams);

impl Message for DetectAgents {
    type Output = DetectResult;
    type Error = Refusal;
}

pub struct DetectAgentsHandler {
    executors: Arc<dyn Executors>,
    clock: Arc<dyn Clock>,
    detected: Mutex<HashMap<String, DetectResult>>,
}

impl DetectAgentsHandler {
    pub fn new(executors: Arc<dyn Executors>, clock: Arc<dyn Clock>) -> Self {
        Self { executors, clock, detected: Mutex::default() }
    }
}

impl Handler<DetectAgents> for DetectAgentsHandler {
    async fn handle(&self, DetectAgents(p): DetectAgents) -> Result<DetectResult, Refusal> {
        let route = routed(self.executors.as_ref(), p.executor.as_deref())?;
        let now = self.clock.now_ms();
        if !p.refresh() {
            if let Some(kept) = self.detected.lock().unwrap().get(&route.executor).filter(|d| now.saturating_sub(d.checked_at_ms) < DETECTION_TTL_MS) {
                return Ok(kept.clone());
            }
        }
        let programs: Vec<&str> = DRIVERS.iter().map(|d| table::program(d)).chain(TOOLS).collect();
        let found: exec_proc::CliDetectResult = read(route.channel.call(exec_proc::CLI_DETECT, json!({"programs": programs})).await.map_err(relay)?.result)?;
        let agents = DRIVERS
            .iter()
            .filter_map(|driver| {
                let program = table::program(driver);
                let cli = found.clis.iter().find(|c| c.program == program && c.installed)?;
                Some(DetectedAgent { driver: driver.to_string(), program: program.into(), installed: true, path: cli.path.clone(), version: cli.version.clone(), error: cli.error.clone(), signed_in: cli.signed_in })
            })
            .collect();
        let tools = TOOLS.iter().map(|p| found.clis.iter().find(|c| c.program == *p).map_or_else(|| DetectedTool { program: p.to_string(), installed: false, path: None, version: None, error: None }, |c| DetectedTool { program: c.program.clone(), installed: c.installed, path: c.path.clone(), version: c.version.clone(), error: c.error.clone() })).collect();
        let result = DetectResult { executor: route.executor.clone(), agents, tools, checked_at_ms: now };
        self.detected.lock().unwrap().insert(route.executor, result.clone());
        Ok(result)
    }
}
