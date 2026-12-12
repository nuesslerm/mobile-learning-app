//! `rca-code ask [options] PROMPT`: one prompt down the rca service's ladder (`runs.ask` on the agent API, a device bearer minted with
//! `wf rca bearers mint --label <caller>`). Every wait has a deadline. `--advisory` makes any failure a log line and exit 0, for a step that
//! must never fail the job it belongs to.
pub mod domain;
pub mod infrastructure;
