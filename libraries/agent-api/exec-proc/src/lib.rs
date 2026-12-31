//! The process actions of the executor contract (`docs/solutions/architecture/rca-executor-channel.md`): `run_command`, which streams its output as output
//! frames before its result, `cancel`, which stops a running one by id and cannot fail, and `cli_detect`, which says which agent CLIs the
//! executor has and their versions.

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
