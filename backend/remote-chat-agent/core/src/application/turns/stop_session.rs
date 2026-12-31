use std::sync::Arc;
use super::Turns;
use use_case::{Handler, Message};

/// Aborts and forgets the session of a thread, and ends the loop that reads it.
pub struct StopSession {
    pub thread: String,
}

impl Message for StopSession {
    type Output = ();
    type Error = String;
}

pub struct StopSessionHandler {
    turns: Arc<Turns>,
}

impl StopSessionHandler {
    pub fn new(turns: Arc<Turns>) -> Self {
        Self { turns }
    }
}

impl Handler<StopSession> for StopSessionHandler {
    async fn handle(&self, StopSession { thread }: StopSession) -> Result<(), String> {
        let stopped = match self.turns.backend_of(&thread) {
            Ok(Some(backend)) => backend.stop_session(&thread).await,
            other => other.map(|_| ()),
        };
        self.turns.ingestions.cancel(&thread);
        stopped
    }
}
