use agent_api_agent::{code, message, InterruptParams, InterruptResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Asks the thread's running turn (the one named, when one is) to stop.
pub struct InterruptTurn(pub InterruptParams);

impl Message for InterruptTurn {
    type Output = InterruptResult;
    type Error = Refusal;
}

pub struct InterruptTurnHandler {
    runner: Arc<TurnRunner>,
}

impl InterruptTurnHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<InterruptTurn> for InterruptTurnHandler {
    async fn handle(&self, InterruptTurn(p): InterruptTurn) -> Result<InterruptResult, Refusal> {
        self.runner.thread(&p.thread)?;
        let turn = self.runner.interrupt(&p.thread, p.turn.as_deref()).ok_or_else(|| Refusal::new(code::NO_TURN, message::no_turn(&p.thread, p.turn.as_deref())))?;
        Ok(InterruptResult { thread: p.thread, turn })
    }
}
