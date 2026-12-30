//! What `wf` plans, runs fresh and restores through the build engine, and that a pass here replays on another machine. Which target reads which
//! file is asked of the graph in `frontend/libraries/build-graph`.
#[path = "flow/support/mod.rs"]
mod support;
#[path = "nx_contract/testing/deployment_probe_cache.rs"]
mod deployment_probe_cache;
#[path = "nx_contract_support/nx_cache.rs"]
mod nx_cache;
#[path = "nx_contract/testing/e2e_fresh.rs"]
mod e2e_fresh;
#[path = "nx_contract/testing/integration_replay.rs"]
mod integration_replay;
#[path = "nx_contract/testing/cli_e2e_selection.rs"]
mod cli_e2e_selection;
#[path = "nx_contract/testing/nx_hash.rs"]
mod nx_hash;
#[path = "nx_contract/testing/nx_flow_plan.rs"]
mod nx_flow_plan;
#[path = "nx_contract_support/cli_e2e_fixture.rs"]
mod cli_e2e_fixture;
#[path = "nx_contract/testing/nx_cli_e2e_plan.rs"]
mod nx_cli_e2e_plan;
#[path = "nx_contract/testing/nx_node_checks_replay.rs"]
mod nx_node_checks_replay;
