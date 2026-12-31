use agent_api_agent::queue::{MoveParams, MoveResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct MovePrompt(pub MoveParams);

impl Message for MovePrompt {
    type Output = MoveResult;
    type Error = Refusal;
}

pub struct MovePromptHandler {
    runner: Arc<TurnRunner>,
}

impl MovePromptHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<MovePrompt> for MovePromptHandler {
    async fn handle(&self, MovePrompt(p): MovePrompt) -> Result<MoveResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::QueueMove { item: p.item, before: p.before })?;
        let (_, items) = self.runner.queue(&p.thread)?;
        Ok(MoveResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, order: items.into_iter().map(|q| q.item).collect() })
    }
}
