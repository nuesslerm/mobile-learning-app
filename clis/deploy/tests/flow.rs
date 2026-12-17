//! The flow tests of `wf ship` and `wf vm`: they enter through the thin `deploy` binary's argv, with
//! git, pnpm, docker, gh, bws, tailscale and npm replaced by stubs, and the bucket, the Expo servers and ClickHouse by fakes behind a
//! fake tailnet.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow_units/testing/ci_build.rs"]
mod ci_build;
#[path = "flow_units/testing/deploy_legs.rs"]
mod deploy_legs;
#[path = "flow_units/testing/legs_app_updates.rs"]
mod legs_app_updates;
#[path = "flow_units/testing/legs_backend_images.rs"]
mod legs_backend_images;
#[path = "flow_units/testing/legs_cli_images.rs"]
mod legs_cli_images;
#[path = "flow_units/testing/legs_registry_inputs.rs"]
mod legs_registry_inputs;
#[path = "flow_units/testing/legs_test_inputs.rs"]
mod legs_test_inputs;
#[path = "flow_units/testing/legs_tail.rs"]
mod legs_tail;
#[path = "flow_units/testing/ship.rs"]
mod ship;
#[path = "flow_units/testing/tailnet.rs"]
mod tailnet;
#[path = "flow_units/testing/vm.rs"]
mod vm;
