use agent_api_agent::lifecycle::{SearchParams, SearchResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct SearchThreads(pub SearchParams);

impl Message for SearchThreads {
    type Output = SearchResult;
    type Error = Refusal;
}

pub struct SearchThreadsHandler {
    runner: Arc<TurnRunner>,
}

impl SearchThreadsHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<SearchThreads> for SearchThreadsHandler {
    async fn handle(&self, SearchThreads(p): SearchThreads) -> Result<SearchResult, Refusal> {
        Ok(SearchResult { matches: self.runner.engine().search(&p.query, p.page() as usize)? })
    }
}
