//! One-shot runs as the routes, the `agent.runs` group and the hourly timer reach them: each call is one use case over the ports of the ladder.
use crate::application::ports::models::{Freshness, Models};
use crate::application::ports::runs::{Refused, Request, RunsPort};
use crate::application::runs::clear_cooldown::{ClearCooldown, ClearCooldownHandler};
use crate::application::runs::list_runs::{ListRuns, ListRunsHandler};
use crate::application::runs::purge_sessions::{PurgeSessions, PurgeSessionsHandler};
use crate::application::runs::read_models::{ReadModels, ReadModelsHandler};
use crate::application::runs::read_run::{ReadRun, ReadRunHandler};
use crate::application::runs::read_run_log::{ReadRunLog, ReadRunLogHandler};
use crate::application::runs::run_once::{RunOnce, RunOnceHandler};
use crate::application::runs::sweep_sessions::{SweepSessions, SweepSessionsHandler};
use crate::application::runs::Runs;
use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;
use use_case::{blocking, UseCase};

pub struct OneShotRuns {
    runs: Arc<Runs>,
    run_once: Arc<UseCase<RunOnce>>,
    sweep: UseCase<SweepSessions>,
    purge: UseCase<PurgeSessions>,
    clear_cooldown: UseCase<ClearCooldown>,
    read_models: UseCase<ReadModels>,
}

impl OneShotRuns {
    pub fn new(runs: Runs) -> Self {
        let runs = Arc::new(runs);
        Self {
            run_once: Arc::new(UseCase::bind(RunOnceHandler::new(runs.clone()))),
            sweep: UseCase::bind(SweepSessionsHandler::new(runs.clone())),
            purge: UseCase::bind(PurgeSessionsHandler::new(runs.clone())),
            clear_cooldown: UseCase::bind(ClearCooldownHandler::new(runs.clone())),
            read_models: UseCase::bind(ReadModelsHandler::new(runs.clone())),
            runs,
        }
    }

    pub(crate) fn run_once(&self) -> Arc<UseCase<RunOnce>> {
        self.run_once.clone()
    }

    pub async fn sweep(&self) -> Result<(), String> {
        self.sweep.run(SweepSessions).await
    }

    pub async fn purge(&self, caller: String) -> Result<usize, String> {
        self.purge.run(PurgeSessions { caller }).await
    }

    pub async fn clear_cooldown(&self, pool: String) -> Result<bool, Refused> {
        self.clear_cooldown.run(ClearCooldown { pool }).await
    }

    pub async fn models(&self, freshness: Freshness) -> Result<Arc<Models>, String> {
        self.read_models.run(ReadModels { freshness }).await
    }

    pub fn log(&self, limit: Option<usize>) -> String {
        let Ok(text) = blocking::UseCase::bind(ReadRunLogHandler::new(self.runs.clone())).run(ReadRunLog { limit });
        text
    }

    pub fn list(&self, agent: Option<String>, text: Option<String>) -> Vec<Value> {
        let Ok(runs) = blocking::UseCase::bind(ListRunsHandler::new(self.runs.clone())).run(ListRuns { agent, text });
        runs
    }

    pub fn detail(&self, run: String) -> Option<Value> {
        let Ok(found) = blocking::UseCase::bind(ReadRunHandler::new(self.runs.clone())).run(ReadRun { run });
        found
    }
}

#[async_trait]
impl RunsPort for OneShotRuns {
    async fn ask(&self, request: Request) -> Result<Value, Refused> {
        self.run_once.run(RunOnce(request)).await
    }
}
