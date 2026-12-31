use agent_api_agent::queue::{EditParams, EditResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct EditPrompt(pub EditParams);

impl Message for EditPrompt {
    type Output = EditResult;
    type Error = Refusal;
}

pub struct EditPromptHandler {
    runner: Arc<TurnRunner>,
}

impl EditPromptHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<EditPrompt> for EditPromptHandler {
    async fn handle(&self, EditPrompt(p): EditPrompt) -> Result<EditResult, Refusal> {
        let _edits = self.runner.edit_holds();
        let events = self.runner.decide(&p.thread, Command::QueueEdit { item: p.item.clone(), prompt: p.prompt })?;
        Ok(EditResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, item: p.item })
    }
}
