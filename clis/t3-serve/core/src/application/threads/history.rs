//! The orchestration HTTP routes a phone reads a thread's past through: `GET /api/orchestration/threads/:threadId/history` and
//! `.../transcript`. Each passes the protocol header (426), the bearer (401) and `orchestration:read` (403) before it reads.
use crate::application::access::gates::EnvironmentRequest;
use crate::application::core::{Core, Refusal};
use crate::domain::history;
use crate::domain::history::HistoryError;
use serde_json::Value;
use t3_contracts::environment::EnvironmentError;
use use_case::blocking::{Handler, Message};

/// `query` is the decoded query string; `cursor` is required, `view=conversation` keeps the conversation rows only.
pub struct ReadHistory<'a> {
    pub request: &'a EnvironmentRequest<'a>,
    pub thread: &'a str,
    pub query: &'a [(String, String)],
}

impl Message for ReadHistory<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadHistory<'_>> for Core {
    fn handle(&mut self, ReadHistory { request, thread, query }: ReadHistory<'_>) -> Result<Value, Refusal> {
        const ROUTE: &str = "threadHistoryPage";
        self.environment_gate(ROUTE, request)?;
        let param = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        let conversation_only = param("view") == Some("conversation");
        self.sync_thread(thread);
        self.engine().read(|state| history::page(state, thread, param("cursor").unwrap_or(""), conversation_only)).map_err(|e| self.history_refusal(ROUTE, e))
    }
}

pub struct ReadTranscript<'a> {
    pub request: &'a EnvironmentRequest<'a>,
    pub thread: &'a str,
}

impl Message for ReadTranscript<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadTranscript<'_>> for Core {
    fn handle(&mut self, ReadTranscript { request, thread }: ReadTranscript<'_>) -> Result<Value, Refusal> {
        const ROUTE: &str = "threadTranscript";
        self.environment_gate(ROUTE, request)?;
        self.sync_thread(thread);
        self.engine().read(|state| history::transcript(state, thread, &self.env().id)).map_err(|e| self.history_refusal(ROUTE, e))
    }
}

impl Core {
    pub(crate) fn history_refusal(&self, route: &'static str, error: HistoryError) -> Refusal {
        self.environment_refusal(
            route,
            match error {
                HistoryError::ThreadNotFound => EnvironmentError::ThreadNotFound,
                HistoryError::InvalidCursor => EnvironmentError::InvalidHistoryCursor,
                HistoryError::TranscriptTooLarge => EnvironmentError::TranscriptTooLarge,
            },
        )
    }
}
