//! The `state` and `state.watch` groups of the agent API (`libraries/agent-api/agent-api-state`) over the `StateStore` port this crate owns.
//! Both groups share one `StateHub`: every write goes through it, so the change stream of a scope sees exactly the writes the store kept.
mod application;
mod domain;
mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use infrastructure::group::{StateGroup, StateWatchGroup};
pub use application::hub::StateHub;
pub use application::ports::StateStore;
pub use domain::change_log::KEEP;

