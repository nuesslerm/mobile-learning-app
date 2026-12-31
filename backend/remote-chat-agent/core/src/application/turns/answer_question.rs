use serde_json::{Map, Value};
use std::sync::Arc;
use super::Turns;
use use_case::{Handler, Message};

/// Gives the agent the answers to what it asked the user.
pub struct AnswerQuestion {
    pub thread: String,
    pub request: String,
    pub answers: Map<String, Value>,
}

impl Message for AnswerQuestion {
    type Output = ();
    type Error = String;
}

pub struct AnswerQuestionHandler {
    turns: Arc<Turns>,
}

impl AnswerQuestionHandler {
    pub fn new(turns: Arc<Turns>) -> Self {
        Self { turns }
    }
}

impl Handler<AnswerQuestion> for AnswerQuestionHandler {
    async fn handle(&self, AnswerQuestion { thread, request, answers }: AnswerQuestion) -> Result<(), String> {
        match self.turns.backend_of(&thread)? {
            Some(backend) => backend.respond_to_user_input(&thread, &request, &answers).await,
            None => Ok(()),
        }
    }
}
