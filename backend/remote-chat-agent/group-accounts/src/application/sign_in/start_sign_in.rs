use super::sessions::Sessions;
use crate::application::failure::Failure;
use crate::application::providers::view;
use agent_api_accounts::{code, AuthView};
use rca_cli_driver::domain::{login_methods, LoginMethod};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Starts a provider's login and answers with the prompt its CLI printed.
pub struct StartSignIn {
    pub provider: String,
    pub method: Option<String>,
}

impl Message for StartSignIn {
    type Output = AuthView;
    type Error = Failure;
}

pub struct StartSignInHandler {
    sessions: Arc<Sessions>,
}

impl StartSignInHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<StartSignIn> for StartSignInHandler {
    async fn handle(&self, StartSignIn { provider, method }: StartSignIn) -> Result<AuthView, Failure> {
        let driver = view::driver_named(&provider)?;
        let offered = login_methods(driver);
        let method = match method {
            None => offered[0],
            Some(name) => LoginMethod::parse(&name).filter(|m| offered.contains(m)).ok_or_else(|| Failure::new(code::UNSUPPORTED_METHOD, format!("{} signs in by {}; {name} is not one of them", driver.id(), offered.iter().map(|m| m.name()).collect::<Vec<_>>().join(" or "))))?,
        };
        Ok(self.sessions.start(driver, method).await?)
    }
}
