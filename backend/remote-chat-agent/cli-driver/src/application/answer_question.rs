use super::live::LiveSessions;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// Answers a question the thread's turn asked; without an answer the person closed it.
pub struct AnswerQuestion {
    pub thread: String,
    pub request: String,
    pub answer: Option<String>,
}

impl Message for AnswerQuestion {
    /// Whether it was waiting.
    type Output = bool;
    type Error = Infallible;
}

pub struct AnswerQuestionHandler {
    live: LiveSessions,
}

impl AnswerQuestionHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<AnswerQuestion> for AnswerQuestionHandler {
    fn handle(&mut self, AnswerQuestion { thread, request, answer }: AnswerQuestion) -> Result<bool, Infallible> {
        Ok(self.live.all().into_iter().any(|d| d.answer_input(&thread, &request, answer.clone())))
    }
}
