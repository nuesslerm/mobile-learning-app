use super::view;
use crate::application::failure::Failure;
use crate::application::sign_in::sessions::Sessions;
use agent_api_accounts::ProviderView;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Reads every provider again. A provider the caller names is checked, and the whole list is read all the same.
pub struct ListProviders {
    pub named: Option<String>,
}

impl Message for ListProviders {
    type Output = Vec<ProviderView>;
    type Error = Failure;
}

pub struct ListProvidersHandler {
    sessions: Arc<Sessions>,
}

impl ListProvidersHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<ListProviders> for ListProvidersHandler {
    async fn handle(&self, ListProviders { named }: ListProviders) -> Result<Vec<ProviderView>, Failure> {
        if let Some(name) = named {
            view::driver_named(&name)?;
        }
        Ok(view::all(&self.sessions).await)
    }
}
