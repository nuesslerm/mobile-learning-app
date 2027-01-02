//! The flow tests of `wf run`: they enter through the thin `wf-run` binary's argv. The engine's two scripts are doubles that print a graph and
//! log what they were asked to run; the real ones are proved in `frontend/libraries/build-graph`.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/run.rs"]
mod run;
