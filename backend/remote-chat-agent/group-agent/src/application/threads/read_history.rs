use agent_api_agent::{HistoryParams, HistoryResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// A page of what happened on a thread after a `seq`.
pub struct ReadHistory(pub HistoryParams);

impl Message for ReadHistory {
    type Output = HistoryResult;
    type Error = Refusal;
}

pub struct ReadHistoryHandler {
    runner: Arc<TurnRunner>,
}

impl ReadHistoryHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ReadHistory> for ReadHistoryHandler {
    async fn handle(&self, ReadHistory(p): ReadHistory) -> Result<HistoryResult, Refusal> {
        let page = self.runner.engine().history(&p.thread, p.after_seq, p.page() as usize, p.include_created_at.unwrap_or(false))?.ok_or_else(|| Refusal::not_found(&p.thread))?;
        Ok(HistoryResult::new(&page.events, page.last_seq, page.more))
    }
}
