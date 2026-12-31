use agent_api_agent::lifecycle::{DeleteParams, DeleteResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Deletes a thread and ends what it runs.
pub struct DeleteThread(pub DeleteParams);

impl Message for DeleteThread {
    type Output = DeleteResult;
    type Error = Refusal;
}

pub struct DeleteThreadHandler {
    runner: Arc<TurnRunner>,
}

impl DeleteThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<DeleteThread> for DeleteThreadHandler {
    async fn handle(&self, DeleteThread(p): DeleteThread) -> Result<DeleteResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::Delete { only_if_unused: p.only_if_unused.unwrap_or(false) })?;
        let deleted = self.runner.state(&p.thread)?.deleted_at_ms.is_some();
        if deleted && !events.is_empty() {
            self.runner.stop_for_delete(&p.thread);
        }
        Ok(DeleteResult { thread: p.thread, deleted, seq: events.last().map(|e| e.seq) })
    }
}
