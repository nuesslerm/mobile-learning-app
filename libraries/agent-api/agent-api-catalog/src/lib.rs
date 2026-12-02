//! The `agent.catalog` group of the agent API (`docs/plans/rca-parity/plan.md`, M7): what an agent driver offers and what an executor has.
//! `models.list` and `commands.list` answer from the service's table of the drivers (the one place that knows a driver's models and modes),
//! `agents.detect` and `skills.list` come from the EXECUTOR (the actions `cli_detect` of `exec-proc` and `skill_scan` of `exec-fs`), never from
//! the service's own disk: the machine that runs the CLI is the machine that has it. Neutral names: snake_case fields, times in milliseconds
//! since the epoch.

mod domain;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::types::*;
