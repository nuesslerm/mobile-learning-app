use std::sync::Arc;
use super::Turns;
use use_case::{Handler, Message};

/// After a restart: tells the backend which session an interrupted turn ran in and aborts it there, so the agent agrees with the engine.
pub struct AbortStaleTurn {
    pub thread: String,
}

impl Message for AbortStaleTurn {
    type Output = ();
    type Error = String;
}

pub struct AbortStaleTurnHandler {
    turns: Arc<Turns>,
}

impl AbortStaleTurnHandler {
    pub fn new(turns: Arc<Turns>) -> Self {
        Self { turns }
    }
}

impl Handler<AbortStaleTurn> for AbortStaleTurnHandler {
    async fn handle(&self, AbortStaleTurn { thread }: AbortStaleTurn) -> Result<(), String> {
        let Some(known) = self.turns.threads.with_thread(&thread, |t| t.cloned())? else { return Ok(()) };
        let Some(backend) = self.turns.backends.get(&known.model_selection.cli) else { return Ok(()) };
        self.turns.adopt(&known, backend);
        backend.interrupt_turn(&thread).await
    }
}
