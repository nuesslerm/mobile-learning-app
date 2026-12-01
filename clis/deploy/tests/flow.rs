//! The flow tests of `wf ship`, `wf check --deployed|--health` and `wf vm`: they enter through the thin `deploy` binary's argv, with
//! git, pnpm, oci, gh, bws, terraform, tailscale, apt, npm and mise replaced by stubs, and vm-ops-api, the bucket, the Expo servers,
//! ClickHouse and ORDS by fakes behind a fake tailnet.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/check.rs"]
mod check;
#[path = "flow/ci_build.rs"]
mod ci_build;
#[path = "flow/deploy_legs.rs"]
mod deploy_legs;
#[path = "flow/report.rs"]
mod report;
#[path = "flow/ship.rs"]
mod ship;
#[path = "flow/tailnet.rs"]
mod tailnet;
#[path = "flow/vm.rs"]
mod vm;
