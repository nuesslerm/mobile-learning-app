//! The flow tests of `wf ship` and `wf vm`: they enter through the thin `deploy` binary's argv, with
//! git, pnpm, docker, gh, bws, tailscale and npm replaced by stubs, and the bucket, the Expo servers and ClickHouse by fakes behind a
//! fake tailnet.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow_units/testing/ci_build.rs"]
mod ci_build;
#[path = "flow_units/testing/ship.rs"]
mod ship;
#[path = "flow_units/testing/tailnet.rs"]
mod tailnet;
#[path = "flow_units/testing/vm.rs"]
mod vm;
