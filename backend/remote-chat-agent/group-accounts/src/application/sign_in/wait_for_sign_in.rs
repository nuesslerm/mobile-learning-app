use super::sessions::{RespondError, Sessions};
use crate::application::failure::Failure;
use agent_api_accounts::AuthView;
use std::sync::Arc;
use std::time::Duration;
use use_case::{Handler, Message};

/// Waits until a login ends or the time is over, and answers its state then.
pub struct WaitForSignIn {
    pub auth: String,
    pub timeout: Duration,
}

impl Message for WaitForSignIn {
    type Output = AuthView;
    type Error = Failure;
}

pub struct WaitForSignInHandler {
    sessions: Arc<Sessions>,
}

impl WaitForSignInHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<WaitForSignIn> for WaitForSignInHandler {
    async fn handle(&self, WaitForSignIn { auth, timeout }: WaitForSignIn) -> Result<AuthView, Failure> {
        self.sessions.complete(&auth, timeout).await.ok_or_else(|| RespondError::Unknown.of(&auth))
    }
}
