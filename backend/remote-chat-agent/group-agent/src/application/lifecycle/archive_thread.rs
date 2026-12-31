use agent_api_agent::lifecycle::{ArchiveParams, ArchiveResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct ArchiveThread(pub ArchiveParams);

impl Message for ArchiveThread {
    type Output = ArchiveResult;
    type Error = Refusal;
}

pub struct ArchiveThreadHandler {
    runner: Arc<TurnRunner>,
}

impl ArchiveThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ArchiveThread> for ArchiveThreadHandler {
    async fn handle(&self, ArchiveThread(p): ArchiveThread) -> Result<ArchiveResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::Archive { archived: p.archive() })?;
        Ok(ArchiveResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: self.runner.state(&p.thread)? })
    }
}
