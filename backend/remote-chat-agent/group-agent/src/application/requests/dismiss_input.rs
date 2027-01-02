use agent_api_agent::requests::{AnswerResult, InputDismissParams};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::waiting::Reply;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The person closed the question without answering it.
pub struct DismissInput(pub InputDismissParams);

impl Message for DismissInput {
    type Output = AnswerResult;
    type Error = Refusal;
}

pub struct DismissInputHandler {
    runner: Arc<TurnRunner>,
}

impl DismissInputHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<DismissInput> for DismissInputHandler {
    async fn handle(&self, DismissInput(p): DismissInput) -> Result<AnswerResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::InputDismiss { request: p.request.clone() })?;
        if !self.runner.waiting().resolve(&p.thread, &p.request, Reply::Dismissed) {
            self.runner.answer_input_session(&p.thread, &p.request, None);
        }
        Ok(AnswerResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, request: p.request })
    }
}
