use agent_api_agent::queue::{DeleteParams, DeleteResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct DeletePrompt(pub DeleteParams);

impl Message for DeletePrompt {
    type Output = DeleteResult;
    type Error = Refusal;
}

pub struct DeletePromptHandler {
    runner: Arc<TurnRunner>,
}

impl DeletePromptHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<DeletePrompt> for DeletePromptHandler {
    async fn handle(&self, DeletePrompt(p): DeletePrompt) -> Result<DeleteResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::QueueDelete { item: p.item.clone() })?;
        Ok(DeleteResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, item: p.item })
    }
}
