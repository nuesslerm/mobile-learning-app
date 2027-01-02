use agent_api_agent::lifecycle::{WorkflowStopParams, WorkflowStopResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Ends the turn the workflow runs in: interrupting the turn is what stops the workflow.
pub struct StopWorkflow(pub WorkflowStopParams);

impl Message for StopWorkflow {
    type Output = WorkflowStopResult;
    type Error = Refusal;
}

pub struct StopWorkflowHandler {
    runner: Arc<TurnRunner>,
}

impl StopWorkflowHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<StopWorkflow> for StopWorkflowHandler {
    async fn handle(&self, StopWorkflow(p): StopWorkflow) -> Result<WorkflowStopResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::WorkflowStop { turn: p.turn.clone(), workflow: p.workflow })?;
        self.runner.interrupt(&p.thread, Some(&p.turn));
        Ok(WorkflowStopResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, turn: p.turn })
    }
}
