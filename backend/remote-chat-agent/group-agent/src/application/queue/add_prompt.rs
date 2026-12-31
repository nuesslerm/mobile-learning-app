use agent_api_agent::queue::{AddParams, AddResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct AddPrompt(pub AddParams);

impl Message for AddPrompt {
    type Output = AddResult;
    type Error = Refusal;
}

pub struct AddPromptHandler {
    runner: Arc<TurnRunner>,
}

impl AddPromptHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<AddPrompt> for AddPromptHandler {
    async fn handle(&self, AddPrompt(p): AddPrompt) -> Result<AddResult, Refusal> {
        if p.attachments.as_ref().is_some_and(|ids| !ids.is_empty()) {
            return Err(Refusal::invalid("attachments are placed by turn.start only: send this message as a turn, or without them"));
        }
        let events = self.runner.decide(&p.thread, Command::QueueAdd(p.clone()))?;
        let item = events.first().and_then(|e| e.data.get("item")).and_then(|v| v.get("item")).and_then(Value::as_str).map(str::to_string).or(p.item.clone());
        let (_, items) = self.runner.queue(&p.thread)?;
        let at = item.as_deref().and_then(|id| items.iter().position(|q| q.item == id));
        let queued = at.and_then(|at| items.get(at)).cloned().ok_or_else(|| Refusal::new(agent_api_agent::code::THREADS_UNAVAILABLE, "the queued prompt is not in the queue"))?;
        Ok(AddResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, item: queued, position: at.map_or(1, |at| at as u32 + 1) })
    }
}
