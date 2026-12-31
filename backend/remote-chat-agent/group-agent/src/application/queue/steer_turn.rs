use agent_api_agent::queue::{SteerParams, SteerResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The running turn goes on with another prompt.
pub struct SteerTurn(pub SteerParams);

impl Message for SteerTurn {
    type Output = SteerResult;
    type Error = Refusal;
}

pub struct SteerTurnHandler {
    runner: Arc<TurnRunner>,
}

impl SteerTurnHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<SteerTurn> for SteerTurnHandler {
    async fn handle(&self, SteerTurn(p): SteerTurn) -> Result<SteerResult, Refusal> {
        let (turn, events) = self.runner.steer(&p).await?;
        Ok(SteerResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, turn })
    }
}
