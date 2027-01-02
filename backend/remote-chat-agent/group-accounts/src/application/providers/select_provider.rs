use super::view;
use crate::application::failure::Failure;
use crate::application::sign_in::sessions::Sessions;
use agent_api_accounts::{code, ProviderView};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Makes a signed-in provider the one a new turn uses by default.
pub struct SelectProvider {
    pub provider: String,
}

impl Message for SelectProvider {
    type Output = Vec<ProviderView>;
    type Error = Failure;
}

pub struct SelectProviderHandler {
    sessions: Arc<Sessions>,
}

impl SelectProviderHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<SelectProvider> for SelectProviderHandler {
    async fn handle(&self, SelectProvider { provider }: SelectProvider) -> Result<Vec<ProviderView>, Failure> {
        let driver = view::driver_named(&provider)?;
        let dirs = self.sessions.dirs();
        dirs.refresh().await;
        if !dirs.signed_in(driver) {
            return Err(Failure::new(code::SIGNED_OUT, format!("{} holds no login; sign it in first", driver.id())));
        }
        dirs.select(driver).map_err(Failure::directory)?;
        Ok(view::all(&self.sessions).await)
    }
}
