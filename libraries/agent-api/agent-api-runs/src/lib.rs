//! The `agent.runs` group of the agent API: `runs.ask` answers one prompt down the service's ladder (its models, retries and shared cooldowns),
//! for a caller that holds a device bearer and no thread (a CI step, a CLI command, a test). The params are the ones of the legacy `POST /runs`
//! (`rca-service-core` `runs::Request`); the result carries the run as the service reports it, whole, until a client needs it typed.

mod domain;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::types::*;
