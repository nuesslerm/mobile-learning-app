use std::sync::Arc;
use super::Turns;
use use_case::{Handler, Message};

/// Aborts the turn the thread's session runs.
pub struct InterruptTurn {
    pub thread: String,
}

impl Message for InterruptTurn {
    type Output = ();
    type Error = String;
}

pub struct InterruptTurnHandler {
    turns: Arc<Turns>,
}

impl InterruptTurnHandler {
    pub fn new(turns: Arc<Turns>) -> Self {
        Self { turns }
    }
}

impl Handler<InterruptTurn> for InterruptTurnHandler {
    async fn handle(&self, InterruptTurn { thread }: InterruptTurn) -> Result<(), String> {
        match self.turns.backend_of(&thread)? {
            Some(backend) => backend.interrupt_turn(&thread).await,
            None => Ok(()),
        }
    }
}
