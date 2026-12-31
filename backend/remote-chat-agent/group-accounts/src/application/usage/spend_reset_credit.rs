use crate::application::failure::Failure;
use crate::application::ports::ProviderAccounts;
use crate::application::providers::view;
use agent_api_accounts::ResetOutcome;
use rca_cli_driver::domain::Driver;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The key of a spend whose caller named none: no two are alike within the process or across restarts.
fn fresh_key() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    format!("rca-{ms}-{}", COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
}

/// Spends a reset credit of the provider's account.
pub struct SpendResetCredit {
    pub provider: String,
    pub idempotency_key: Option<String>,
}

impl Message for SpendResetCredit {
    type Output = (Driver, ResetOutcome);
    type Error = Failure;
}

pub struct SpendResetCreditHandler {
    accounts: Arc<dyn ProviderAccounts>,
}

impl SpendResetCreditHandler {
    pub fn new(accounts: Arc<dyn ProviderAccounts>) -> Self {
        Self { accounts }
    }
}

impl Handler<SpendResetCredit> for SpendResetCreditHandler {
    async fn handle(&self, SpendResetCredit { provider, idempotency_key }: SpendResetCredit) -> Result<(Driver, ResetOutcome), Failure> {
        let driver = view::driver_named(&provider)?;
        let key = idempotency_key.unwrap_or_else(fresh_key);
        Ok((driver, self.accounts.reset_credit(driver, &key).await?))
    }
}
