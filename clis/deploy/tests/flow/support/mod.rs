//! The doubles of the flow tests: the shared test kit, which runs `deploy` (or `WF_BIN`) with stubs first on its PATH, and the
//! fixtures of this crate.
pub use wf_testkit::*;

mod ship;
pub(crate) use ship::Ship;

pub(crate) mod deploy_legs;
