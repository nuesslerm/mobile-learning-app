use agent_api_agent::{CreateParams, ThreadView};
use crate::application::ports::engine::NewThread;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The title of a thread whose creator named none.
const UNTITLED: &str = "New thread";

/// The thread of that id as it already is, when there is one, so a retried create is safe.
pub struct CreateThread(pub CreateParams);

impl Message for CreateThread {
    type Output = ThreadView;
    type Error = Refusal;
}

pub struct CreateThreadHandler {
    runner: Arc<TurnRunner>,
}

impl CreateThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<CreateThread> for CreateThreadHandler {
    async fn handle(&self, CreateThread(p): CreateThread) -> Result<ThreadView, Refusal> {
        let id = p.thread.unwrap_or_else(|| self.runner.engine().new_id());
        Ok(self.runner.engine().create(NewThread { id, title: p.title.unwrap_or_else(|| UNTITLED.into()), workspace: p.workspace, driver: p.driver, model: p.model })?)
    }
}
