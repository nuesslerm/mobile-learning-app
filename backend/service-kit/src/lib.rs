//! What every backend service of this repo shares: logging and OTLP export with secrets scrubbed, the request trace layer,
//! the heartbeat, graceful shutdown and the rate limit. Everything else is the standard crate, used directly by the service.


mod infrastructure;

/// Logging and export, shared with the CLIs: `telemetry::init!("<service>", extra_secrets)` once at start.
pub use telemetry;
pub use telemetry::redact;

#[cfg(feature = "blackbox")]
pub use infrastructure::{blackbox};
#[cfg(feature = "e2e")]
pub use infrastructure::{e2e};
#[cfg(feature = "outbound")]
pub use infrastructure::outbound;
pub use infrastructure::{heartbeat, secrets, shutdown, trace};
#[cfg(feature = "rate-limit")]
pub use infrastructure::{rate_limit};
