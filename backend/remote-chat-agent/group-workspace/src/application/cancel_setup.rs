use super::relay::Refusal;
use super::setup::Runs;
use agent_api_workspace::worktrees::CancelResult;
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Stops the setup of a worktree; one that had finished stays as it ended.
pub struct CancelSetup {
    pub workspace: String,
}

impl Message for CancelSetup {
    type Output = CancelResult;
    type Error = Refusal;
}

pub struct CancelSetupHandler {
    executors: Arc<dyn Executors>,
    runs: Arc<Runs>,
}

impl CancelSetupHandler {
    pub fn new(executors: Arc<dyn Executors>, runs: Arc<Runs>) -> Self {
        Self { executors, runs }
    }
}

impl Handler<CancelSetup> for CancelSetupHandler {
    async fn handle(&self, CancelSetup { workspace }: CancelSetup) -> Result<CancelResult, Refusal> {
        let run = self.runs.of(self.executors.as_ref(), &workspace)?;
        Ok(CancelResult { workspace, cancelled: run.cancel() })
    }
}
