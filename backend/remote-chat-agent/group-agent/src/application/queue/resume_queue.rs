use agent_api_agent::queue::{code, ResumeParams, ResumeResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Releases the hold, and starts the first prompt (the one named, which the engine moved to the front) when no turn runs.
pub struct ResumeQueue(pub ResumeParams);

impl Message for ResumeQueue {
    type Output = ResumeResult;
    type Error = Refusal;
}

pub struct ResumeQueueHandler {
    runner: Arc<TurnRunner>,
}

impl ResumeQueueHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ResumeQueue> for ResumeQueueHandler {
    async fn handle(&self, ResumeQueue(p): ResumeQueue) -> Result<ResumeResult, Refusal> {
        let events = {
            let edits = self.runner.edit_holds();
            if p.item.as_deref().is_some_and(|item| edits.holds(&p.thread, item)) {
                return Err(Refusal::new(code::ITEM_EDITING, "This queued message is being edited."));
            }
            self.runner.decide(&p.thread, Command::QueueResume { item: p.item })?
        };
        let seq = self.runner.seq_of(&p.thread, &events)?;
        let started = self.runner.start_next(&p.thread).await;
        Ok(ResumeResult { thread: p.thread, held: false, started, seq })
    }
}
