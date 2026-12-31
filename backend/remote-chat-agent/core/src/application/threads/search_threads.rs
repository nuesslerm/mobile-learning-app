use crate::domain::queries::{self, SearchHit};
use std::sync::Arc;
use super::Threads;
use use_case::blocking::{Handler, Message};

/// The threads whose title or a message holds every word of `query` (`domain::queries::search`), at most `limit`.
pub struct SearchThreads {
    pub query: String,
    pub limit: usize,
}

impl Message for SearchThreads {
    type Output = Vec<SearchHit>;
    type Error = String;
}

pub struct SearchThreadsHandler {
    threads: Arc<Threads>,
}

impl SearchThreadsHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<SearchThreads> for SearchThreadsHandler {
    fn handle(&mut self, SearchThreads { query, limit }: SearchThreads) -> Result<Vec<SearchHit>, String> {
        let mut st = self.threads.lock();
        self.threads.hydrate_all(&mut st)?;
        Ok(queries::search(&st.model, &query, limit))
    }
}
