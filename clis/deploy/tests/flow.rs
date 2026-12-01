//! The flow tests of `wf ship` and `wf vm`: they enter through the thin `deploy` binary's argv, with
//! git, pnpm, docker, gh, bws, tailscale and npm replaced by stubs, and the bucket, the Expo servers and ClickHouse by fakes behind a
//! fake tailnet.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/ci_build.rs"]
mod ci_build;
#[path = "flow/deploy_legs.rs"]
mod deploy_legs;
#[path = "flow/ship.rs"]
mod ship;
#[path = "flow/tailnet.rs"]
mod tailnet;
#[path = "flow/vm.rs"]
mod vm;
