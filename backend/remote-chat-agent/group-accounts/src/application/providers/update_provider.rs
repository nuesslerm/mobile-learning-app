use crate::application::failure::Failure;
use crate::application::ports::ProviderAccounts;
use crate::application::providers::view;
use agent_api_accounts::Updated;
use rca_cli_driver::domain::Driver;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Runs the update of a provider's CLI.
pub struct UpdateProvider {
    pub provider: String,
}

impl Message for UpdateProvider {
    type Output = (Driver, Updated);
    type Error = Failure;
}

pub struct UpdateProviderHandler {
    accounts: Arc<dyn ProviderAccounts>,
}

impl UpdateProviderHandler {
    pub fn new(accounts: Arc<dyn ProviderAccounts>) -> Self {
        Self { accounts }
    }
}

impl Handler<UpdateProvider> for UpdateProviderHandler {
    async fn handle(&self, UpdateProvider { provider }: UpdateProvider) -> Result<(Driver, Updated), Failure> {
        let driver = view::driver_named(&provider)?;
        Ok((driver, self.accounts.update(driver).await?))
    }
}
