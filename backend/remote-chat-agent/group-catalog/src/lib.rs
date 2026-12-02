//! The `agent.catalog` group of the agent API (`libraries/agent-api/agent-api-catalog`). `table` is the service's own knowledge of the drivers
//! (their models and modes); `service::Catalog` asks the EXECUTOR which agent CLIs it has (`cli_detect`) and which skills it holds
//! (`skill_scan`), keeping a detection for a short while; `group` answers the methods.
mod application;
mod domain;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::group::{CatalogGroup, SERVED};
pub use application::ports::{Clock, Refusal, Speech};
pub use application::service::Catalog;

pub use application::{group, ports, service};
pub use domain::table;
