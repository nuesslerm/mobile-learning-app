use agent_api_agent::queue::ListResult;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The prompts that wait for a turn to end, and which of them are being edited.
pub struct ListQueue {
    pub thread: String,
}

impl Message for ListQueue {
    type Output = ListResult;
    type Error = Refusal;
}

pub struct ListQueueHandler {
    runner: Arc<TurnRunner>,
}

impl ListQueueHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ListQueue> for ListQueueHandler {
    async fn handle(&self, ListQueue { thread }: ListQueue) -> Result<ListResult, Refusal> {
        let edits = self.runner.edit_holds();
        let (held, items) = self.runner.queue(&thread)?;
        let editing = items.iter().filter(|item| edits.holds(&thread, &item.item)).map(|item| item.item.clone()).collect();
        Ok(ListResult { thread, held, items, editing })
    }
}
