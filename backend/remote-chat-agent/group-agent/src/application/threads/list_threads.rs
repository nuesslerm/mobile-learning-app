use agent_api_agent::ListResult;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Every thread, the one with the newest activity first.
pub struct ListThreads;

impl Message for ListThreads {
    type Output = ListResult;
    type Error = Refusal;
}

pub struct ListThreadsHandler {
    runner: Arc<TurnRunner>,
}

impl ListThreadsHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ListThreads> for ListThreadsHandler {
    async fn handle(&self, _: ListThreads) -> Result<ListResult, Refusal> {
        Ok(ListResult { threads: self.runner.engine().list()? })
    }
}
