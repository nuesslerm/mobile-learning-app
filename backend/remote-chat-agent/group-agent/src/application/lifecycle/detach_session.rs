use agent_api_agent::lifecycle::{DetachParams, DetachResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Forgets the CLI conversation `session`: the next turn starts a fresh one.
pub struct DetachSession(pub DetachParams);

impl Message for DetachSession {
    type Output = DetachResult;
    type Error = Refusal;
}

pub struct DetachSessionHandler {
    runner: Arc<TurnRunner>,
}

impl DetachSessionHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<DetachSession> for DetachSessionHandler {
    async fn handle(&self, DetachSession(p): DetachSession) -> Result<DetachResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::Detach { session: p.session.clone(), reason: p.reason })?;
        self.runner.forget_session(&p.thread);
        Ok(DetachResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, session: p.session })
    }
}
