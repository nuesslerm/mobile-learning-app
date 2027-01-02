use agent_api_agent::ThreadView;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct ReadThread {
    pub thread: String,
}

impl Message for ReadThread {
    type Output = ThreadView;
    type Error = Refusal;
}

pub struct ReadThreadHandler {
    runner: Arc<TurnRunner>,
}

impl ReadThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ReadThread> for ReadThreadHandler {
    async fn handle(&self, ReadThread { thread }: ReadThread) -> Result<ThreadView, Refusal> {
        self.runner.thread(&thread)
    }
}
