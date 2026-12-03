//! The file actions of the executor contract (`docs/plans/rca-client/protocol.md`): each action's arguments as the executor reads them from
//! a request's `args`, and its result as it goes on the wire. Paths are relative to the executor's root; confining them is the executor's.

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
