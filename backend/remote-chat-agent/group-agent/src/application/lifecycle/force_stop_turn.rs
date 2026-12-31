use agent_api_agent::lifecycle::{ForceStopOutcome, ForceStopParams, ForceStopResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Ends the thread's turn and its process now.
pub struct ForceStopTurn(pub ForceStopParams);

impl Message for ForceStopTurn {
    type Output = ForceStopResult;
    type Error = Refusal;
}

pub struct ForceStopTurnHandler {
    runner: Arc<TurnRunner>,
}

impl ForceStopTurnHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ForceStopTurn> for ForceStopTurnHandler {
    async fn handle(&self, ForceStopTurn(p): ForceStopTurn) -> Result<ForceStopResult, Refusal> {
        let events = self.runner.force_stop(&p.thread, p.turn)?;
        let turn = events.first().and_then(|e| e.turn.clone()).unwrap_or_default();
        Ok(ForceStopResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, turn, outcome: ForceStopOutcome::Killed, shared_with: Vec::new() })
    }
}
