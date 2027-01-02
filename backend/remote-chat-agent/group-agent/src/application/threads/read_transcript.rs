use agent_api_agent::TranscriptResult;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The thread as a conversation: its events folded into messages, tools and files.
pub struct ReadTranscript {
    pub thread: String,
}

impl Message for ReadTranscript {
    type Output = TranscriptResult;
    type Error = Refusal;
}

pub struct ReadTranscriptHandler {
    runner: Arc<TurnRunner>,
}

impl ReadTranscriptHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ReadTranscript> for ReadTranscriptHandler {
    async fn handle(&self, ReadTranscript { thread }: ReadTranscript) -> Result<TranscriptResult, Refusal> {
        let page = self.runner.engine().history(&thread, 0, usize::MAX, false)?.ok_or_else(|| Refusal::not_found(&thread))?;
        Ok(TranscriptResult::fold(&thread, &page.events))
    }
}
