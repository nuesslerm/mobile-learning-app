//! The Nx cache's contract (owner, 18 Oct): a task runs again exactly when one of its inputs changed and is replayed exactly when none did,
//! proved against the real Nx on a copy of this repository and on a fixture of cargo workspaces (`flow/nx_crates.rs`),
//! and the build cache shim's own contract with Nx (`flow/cache_contract.rs`). It is its own test binary, the `cargo-contract` task of this crate, because it takes minutes (real Nx
//! runs over a hundred projects, dozens of times): `wf ci plan tests` runs it when a file that can move the contract changed, and the
//! pipeline's other flow tests (`flow.rs`) run on every change to the crate.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "nx_contract/cache_contract.rs"]
mod cache_contract;
#[path = "nx_contract_support/nx_cache.rs"]
mod nx_cache;

#[path = "nx_contract/e2e_fresh.rs"]
mod e2e_fresh;

#[path = "nx_contract/integration_replay.rs"]
mod integration_replay;

#[path = "nx_contract/cli_e2e_selection.rs"]
mod cli_e2e_selection;

#[path = "nx_contract/service_check_replay.rs"]
mod service_check_replay;

#[path = "nx_contract_support/nx_crates.rs"]
mod nx_crates;

#[path = "nx_contract/crate_chain_flow.rs"]
mod crate_chain_flow;

#[path = "nx_contract/crate_chain_inputs.rs"]
mod crate_chain_inputs;

#[path = "nx_contract/crate_discovery.rs"]
mod crate_discovery;

#[path = "nx_contract/crate_flow_groups.rs"]
mod crate_flow_groups;

#[path = "nx_contract/crate_flow_inputs.rs"]
mod crate_flow_inputs;

#[path = "nx_contract/crate_lock_inputs.rs"]
mod crate_lock_inputs;

#[path = "nx_contract/crate_platform_tiers.rs"]
mod crate_platform_tiers;

#[path = "nx_contract/crate_service_inputs.rs"]
mod crate_service_inputs;

#[path = "nx_contract/crate_workspace_inputs.rs"]
mod crate_workspace_inputs;

#[path = "nx_contract/nx_hash.rs"]
mod nx_hash;
#[path = "nx_contract/nx_plan.rs"]
mod nx_plan;
#[path = "nx_contract/nx_e2e_1.rs"]
mod nx_e2e_1;
#[path = "nx_contract/nx_e2e_2.rs"]
mod nx_e2e_2;
#[path = "nx_contract/nx_e2e_3.rs"]
mod nx_e2e_3;
#[path = "nx_contract_support/nx_rerun.rs"]
mod nx_rerun;
#[path = "nx_contract/nx_rerun_partition.rs"]
mod nx_rerun_partition;
#[path = "nx_contract/nx_rerun_1.rs"]
mod nx_rerun_1;
#[path = "nx_contract/nx_rerun_2.rs"]
mod nx_rerun_2;
#[path = "nx_contract/nx_rerun_3.rs"]
mod nx_rerun_3;

