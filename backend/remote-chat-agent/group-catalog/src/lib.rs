//! The `agent.catalog` group of the agent API (`libraries/agent-api/agent-api-catalog`). `table` is the service's own knowledge of the drivers
//! (their models and modes); the use cases ask the EXECUTOR which agent CLIs it has (`cli_detect`, kept for a short while) and which skills it
//! holds (`skill_scan`); `infrastructure::group` answers the methods.
mod application;
mod domain;
mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use infrastructure::group::{CatalogGroup, SERVED};
pub use application::ports::{Clock, Refusal, Speech};

pub use domain::table;
