//! The model ladder as an optional plugin of rca-core: failure classification and rung selection, the pool cooldown
//! ledger and the run loop that rotates rungs. Pure logic with no I/O; the caller supplies the stores through `RunHost`.
//! Behaviour is pinned by `tests/flow/golden/rca-ladder.json`, whose outputs the TypeScript implementation produced.

mod domain;
pub mod testing;

pub use domain::{entry, ladder, ords_store, pool_ledger, run, store, subscription, table};
pub use testing::file_store;
