use super::sessions::Sessions;
use crate::application::failure::Failure;
use agent_api_accounts::AuthView;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Ends a running login: its command is killed.
pub struct CancelSignIn {
    pub auth: String,
}

impl Message for CancelSignIn {
    type Output = AuthView;
    type Error = Failure;
}

pub struct CancelSignInHandler {
    sessions: Arc<Sessions>,
}

impl CancelSignInHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<CancelSignIn> for CancelSignInHandler {
    async fn handle(&self, CancelSignIn { auth }: CancelSignIn) -> Result<AuthView, Failure> {
        self.sessions.cancel(&auth).map_err(|e| e.of(&auth))
    }
}
