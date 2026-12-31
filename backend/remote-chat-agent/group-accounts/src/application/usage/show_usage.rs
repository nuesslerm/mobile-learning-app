use crate::application::ports::{AccountError, ProviderAccounts};
use crate::application::providers::view;
use crate::application::sign_in::sessions::Sessions;
use agent_api_accounts::{ProviderStatus, UsageRow};
use rca_cli_driver::domain::DRIVERS;
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One row for each provider; a provider that holds a login is asked for its limits at the host, and one that could not answer says why.
pub struct ShowUsage;

impl Message for ShowUsage {
    type Output = Vec<UsageRow>;
    type Error = Infallible;
}

pub struct ShowUsageHandler {
    sessions: Arc<Sessions>,
    accounts: Arc<dyn ProviderAccounts>,
}

impl ShowUsageHandler {
    pub fn new(sessions: Arc<Sessions>, accounts: Arc<dyn ProviderAccounts>) -> Self {
        Self { sessions, accounts }
    }
}

impl Handler<ShowUsage> for ShowUsageHandler {
    async fn handle(&self, _: ShowUsage) -> Result<Vec<UsageRow>, Infallible> {
        self.sessions.dirs().refresh().await;
        let mut rows = Vec::new();
        for driver in DRIVERS {
            let status = view::status_of(&self.sessions, driver);
            let asked = if status == ProviderStatus::SignedIn { self.accounts.limits(driver).await } else { Ok(None) };
            let (limits, limits_error) = match asked {
                Ok(limits) => (limits, None),
                Err(AccountError::NotSupported(why) | AccountError::Unavailable(why)) => (None, Some(why)),
            };
            rows.push(UsageRow { provider: driver.id().to_string(), status, limits, limits_error });
        }
        Ok(rows)
    }
}
