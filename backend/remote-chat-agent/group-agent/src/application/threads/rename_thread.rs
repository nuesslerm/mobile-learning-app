use agent_api_agent::{RenameParams, ThreadView};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct RenameThread(pub RenameParams);

impl Message for RenameThread {
    type Output = ThreadView;
    type Error = Refusal;
}

pub struct RenameThreadHandler {
    runner: Arc<TurnRunner>,
}

impl RenameThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<RenameThread> for RenameThreadHandler {
    async fn handle(&self, RenameThread(p): RenameThread) -> Result<ThreadView, Refusal> {
        self.runner.decide(&p.thread, Command::Rename { title: p.title })?;
        self.runner.thread(&p.thread)
    }
}
