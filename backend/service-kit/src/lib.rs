//! What every backend service of this repo shares: logging and OTLP export with secrets scrubbed, the request trace layer,
//! the heartbeat, graceful shutdown and the rate limit. Everything else is the standard crate, used directly by the service.


mod infrastructure;

/// Logging and export, shared with the CLIs: `telemetry::init!("<service>", extra_secrets)` once at start.
pub use telemetry;
pub use telemetry::redact;

pub use infrastructure::{blackbox, e2e, heartbeat, rate_limit, secrets, shutdown, trace};
