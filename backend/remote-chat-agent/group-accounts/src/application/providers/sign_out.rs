use super::view;
use crate::application::failure::Failure;
use crate::application::sign_in::sessions::Sessions;
use agent_api_accounts::ProviderView;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Ends the provider's login, a running one first, and the choice of it.
pub struct SignOut {
    pub provider: String,
}

impl Message for SignOut {
    type Output = ProviderView;
    type Error = Failure;
}

pub struct SignOutHandler {
    sessions: Arc<Sessions>,
}

impl SignOutHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<SignOut> for SignOutHandler {
    async fn handle(&self, SignOut { provider }: SignOut) -> Result<ProviderView, Failure> {
        let driver = view::driver_named(&provider)?;
        self.sessions.cancel_for(driver);
        let dirs = self.sessions.dirs();
        dirs.logout(driver).await.map_err(Failure::directory)?;
        if dirs.selected() == Some(driver) {
            dirs.deselect().map_err(Failure::directory)?;
        }
        Ok(view::view_of(&self.sessions, driver))
    }
}
