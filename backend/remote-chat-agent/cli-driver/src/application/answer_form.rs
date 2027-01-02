use super::live::LiveSessions;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// Answers each question of a form the thread's turn asked, in order.
pub struct AnswerForm {
    pub thread: String,
    pub request: String,
    pub answers: Vec<String>,
}

impl Message for AnswerForm {
    /// Whether it was waiting.
    type Output = bool;
    type Error = Infallible;
}

pub struct AnswerFormHandler {
    live: LiveSessions,
}

impl AnswerFormHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<AnswerForm> for AnswerFormHandler {
    fn handle(&mut self, AnswerForm { thread, request, answers }: AnswerForm) -> Result<bool, Infallible> {
        Ok(self.live.all().into_iter().any(|d| d.answer_form(&thread, &request, answers.clone())))
    }
}
