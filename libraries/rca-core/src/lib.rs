//! The generic core of remote-chat-agent's model runs: run log, stats, savings, the opencode stream parser. Pure
//! logic with no I/O, so `wf` and the service can share it. The ladder lives in the `rca-ladder` plugin.
//! Behaviour is pinned by `tests/flow/golden/rca-core.json`, whose outputs the TypeScript implementation produced.

mod domain;

pub use domain::{opencode, run_log, savings, stats, text, time};
