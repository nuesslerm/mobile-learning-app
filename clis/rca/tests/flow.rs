//! The flow tests of `wf rca ask` and the git-state worker: they enter through the thin `rca` binary's argv, with opencode, git, pnpm
//! and the ladder's pricing source replaced by stubs, and vm-ops-api by the fake of `wf_tailnet::testing` behind a fake tailnet.
exec_testkit::fake_entry!();

#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/ask.rs"]
mod ask;

#[path = "flow/worker.rs"]
mod worker;

#[path = "flow/login.rs"]
mod login;

#[path = "flow/mcp.rs"]
mod mcp;

#[path = "flow/local_services.rs"]
mod local_services;

#[path = "flow/capture.rs"]
mod capture;

#[path = "flow/models.rs"]
mod models;

#[path = "flow/experiment.rs"]
mod experiment;
