//! How a provider stands: the driver a caller names, and what the service shows of it.
use crate::application::failure::Failure;
use crate::application::sign_in::sessions::Sessions;
use agent_api_accounts::{code, ProviderStatus, ProviderView};
use rca_cli_driver::domain::{login_methods, Driver, DRIVERS};

pub(crate) fn driver_named(name: &str) -> Result<Driver, Failure> {
    Driver::parse(name).ok_or_else(|| Failure::new(code::UNKNOWN_PROVIDER, format!("{name} is not a provider; the providers are {}", DRIVERS.iter().map(|d| d.id()).collect::<Vec<_>>().join(", "))))
}

pub(crate) fn status_of(sessions: &Sessions, driver: Driver) -> ProviderStatus {
    if sessions.pending_for(driver) {
        ProviderStatus::Authenticating
    } else if sessions.dirs().signed_in(driver) {
        ProviderStatus::SignedIn
    } else {
        ProviderStatus::SignedOut
    }
}

pub(crate) fn view_of(sessions: &Sessions, driver: Driver) -> ProviderView {
    let selected = sessions.dirs().selected() == Some(driver);
    ProviderView { provider: driver.id().to_string(), status: status_of(sessions, driver), selected, auth_methods: login_methods(driver).into_iter().map(|m| m.name().to_string()).collect() }
}

/// Every provider, after its login was read again.
pub(crate) async fn all(sessions: &Sessions) -> Vec<ProviderView> {
    sessions.dirs().refresh().await;
    DRIVERS.iter().map(|d| view_of(sessions, *d)).collect()
}
