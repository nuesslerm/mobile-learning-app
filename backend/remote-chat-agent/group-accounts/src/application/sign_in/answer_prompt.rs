use super::sessions::Sessions;
use crate::application::failure::Failure;
use agent_api_accounts::AuthView;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Sends the pasted text to a login that waits for one.
pub struct AnswerPrompt {
    pub auth: String,
    pub text: String,
}

impl Message for AnswerPrompt {
    type Output = AuthView;
    type Error = Failure;
}

pub struct AnswerPromptHandler {
    sessions: Arc<Sessions>,
}

impl AnswerPromptHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<AnswerPrompt> for AnswerPromptHandler {
    async fn handle(&self, AnswerPrompt { auth, text }: AnswerPrompt) -> Result<AuthView, Failure> {
        self.sessions.respond(&auth, &text).map_err(|e| e.of(&auth))
    }
}
