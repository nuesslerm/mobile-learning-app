use agent_api_agent::requests::{AnswerResult, InputAnswer, InputAnswerParams};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::waiting::Reply;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct AnswerInput(pub InputAnswerParams);

impl Message for AnswerInput {
    type Output = AnswerResult;
    type Error = Refusal;
}

pub struct AnswerInputHandler {
    runner: Arc<TurnRunner>,
}

impl AnswerInputHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<AnswerInput> for AnswerInputHandler {
    async fn handle(&self, AnswerInput(p): AnswerInput) -> Result<AnswerResult, Refusal> {
        let form_len = self.runner.sessions().form_len(&p.thread, &p.request);
        let recorded = match (&p.answer, form_len) {
            (InputAnswer::Text(answer), None) => answer.clone(),
            (InputAnswer::Text(_), Some(1)) => String::new(),
            (InputAnswer::Form(answers), Some(count)) if answers.len() == count => String::new(),
            _ => return Err(Refusal::new("INVALID_PARAMS", "Answers do not match a pending Codex question")),
        };
        let events = self.runner.decide(&p.thread, Command::InputAnswer { request: p.request.clone(), answer: recorded })?;
        match p.answer {
            InputAnswer::Text(answer) => {
                if !self.runner.waiting().resolve(&p.thread, &p.request, Reply::Input(answer.clone())) {
                    self.runner.answer_input_session(&p.thread, &p.request, Some(answer));
                }
            }
            InputAnswer::Form(answers) => {
                self.runner.sessions().answer_form(&p.thread, &p.request, answers);
            }
        }
        Ok(AnswerResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, request: p.request })
    }
}
