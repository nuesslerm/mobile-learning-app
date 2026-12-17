//! The Nx cache contract against the real workspace and isolated Cargo fixtures.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "nx_contract/testing/cache_contract.rs"]
mod cache_contract;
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

#[path = "nx_contract/testing/service_check_replay.rs"]
mod service_check_replay;

#[path = "nx_contract_support/nx_crates.rs"]
mod nx_crates;

#[path = "nx_contract/testing/crate_chain_flow.rs"]
mod crate_chain_flow;

#[path = "nx_contract/testing/crate_chain_inputs.rs"]
mod crate_chain_inputs;

#[path = "nx_contract/testing/crate_discovery.rs"]
mod crate_discovery;

#[path = "nx_contract/testing/crate_flow_groups.rs"]
mod crate_flow_groups;

#[path = "nx_contract/testing/crate_flow_inputs.rs"]
mod crate_flow_inputs;

#[path = "nx_contract/testing/crate_lock_inputs.rs"]
mod crate_lock_inputs;

#[path = "nx_contract/testing/crate_platform_tiers.rs"]
mod crate_platform_tiers;

#[path = "nx_contract/testing/crate_service_inputs.rs"]
mod crate_service_inputs;

#[path = "nx_contract/testing/crate_workspace_inputs.rs"]
mod crate_workspace_inputs;

#[path = "nx_contract/testing/nx_hash.rs"]
mod nx_hash;
#[path = "nx_contract/testing/nx_native_build_inputs.rs"]
mod nx_native_build_inputs;
#[path = "nx_contract/testing/nx_flow_plan.rs"]
mod nx_flow_plan;
#[path = "nx_contract/testing/nx_flow_cache_inputs.rs"]
mod nx_flow_cache_inputs;
#[path = "nx_contract/testing/nx_flow_cli_dependencies.rs"]
mod nx_flow_cli_dependencies;
#[path = "nx_contract/testing/nx_flow_cli_lockfile.rs"]
mod nx_flow_cli_lockfile;
#[path = "nx_contract/testing/nx_flow_deployment.rs"]
mod nx_flow_deployment;
#[path = "nx_contract/testing/nx_flow_device_tools.rs"]
mod nx_flow_device_tools;
#[path = "nx_contract/testing/nx_flow_execution.rs"]
mod nx_flow_execution;
#[path = "nx_contract/testing/nx_flow_operator_tools.rs"]
mod nx_flow_operator_tools;
#[path = "nx_contract/testing/nx_flow_planner.rs"]
mod nx_flow_planner;
#[path = "nx_contract/testing/nx_flow_registry.rs"]
mod nx_flow_registry;
#[path = "nx_contract/testing/nx_flow_replay.rs"]
mod nx_flow_replay;
#[path = "nx_contract/testing/nx_flow_test_sources.rs"]
mod nx_flow_test_sources;
#[path = "nx_contract/testing/nx_flow_test_support.rs"]
mod nx_flow_test_support;
#[path = "nx_contract/testing/nx_flow_unrelated_files.rs"]
mod nx_flow_unrelated_files;
#[path = "nx_contract/testing/nx_flow_workspace_lockfiles.rs"]
mod nx_flow_workspace_lockfiles;
#[path = "nx_contract_support/cli_e2e_fixture.rs"]
mod cli_e2e_fixture;
#[path = "nx_contract/testing/nx_cli_e2e_plan.rs"]
mod nx_cli_e2e_plan;
#[path = "nx_contract/testing/nx_cli_e2e_modules.rs"]
mod nx_cli_e2e_modules;
#[path = "nx_contract/testing/nx_cli_e2e_dependencies.rs"]
mod nx_cli_e2e_dependencies;
#[path = "nx_contract/testing/nx_cli_e2e_exclusions.rs"]
mod nx_cli_e2e_exclusions;
#[path = "nx_contract_support/chain_hashes.rs"]
mod chain_hashes;
#[path = "nx_contract/testing/nx_chain_build.rs"]
mod nx_chain_build;
#[path = "nx_contract/testing/nx_chain_suite.rs"]
mod nx_chain_suite;
#[path = "nx_contract/testing/nx_chain_references.rs"]
mod nx_chain_references;
#[path = "nx_contract/testing/nx_chain_excluded.rs"]
mod nx_chain_excluded;
#[path = "nx_contract/testing/nx_replay_inputs.rs"]
mod nx_replay_inputs;
#[path = "nx_contract/testing/nx_node_checks_replay.rs"]
mod nx_node_checks_replay;
#[path = "nx_contract/testing/nx_e2e_app_inputs.rs"]
mod nx_e2e_app_inputs;
#[path = "nx_contract/testing/nx_e2e_backend_isolation.rs"]
mod nx_e2e_backend_isolation;
#[path = "nx_contract/testing/nx_e2e_browser_runtime.rs"]
mod nx_e2e_browser_runtime;
#[path = "nx_contract/testing/nx_e2e_cli_routing.rs"]
mod nx_e2e_cli_routing;
#[path = "nx_contract/testing/nx_e2e_development_inputs.rs"]
mod nx_e2e_development_inputs;
#[path = "nx_contract/testing/nx_e2e_device_drivers.rs"]
mod nx_e2e_device_drivers;
#[path = "nx_contract/testing/nx_e2e_feature_rings.rs"]
mod nx_e2e_feature_rings;
#[path = "nx_contract/testing/nx_e2e_feature_scope.rs"]
mod nx_e2e_feature_scope;
#[path = "nx_contract/testing/nx_e2e_replay.rs"]
mod nx_e2e_replay;
#[path = "nx_contract/testing/nx_e2e_runbook_inputs.rs"]
mod nx_e2e_runbook_inputs;
#[path = "nx_contract_support/nx_rerun.rs"]
mod nx_rerun;
#[path = "nx_contract/testing/nx_node_inputs.rs"]
mod nx_node_inputs;
