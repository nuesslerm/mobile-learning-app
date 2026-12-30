//! The flow tests of `wf ci plan` (tests, tags, mimic), `wf test run --lane`, `wf test drift`, `wf test publish`, `wf ci`, `wf check --staged`,
//! `wf check --budget`: they enter through the thin `pipeline` binary's argv, with pnpm, nx, git and gh replaced by stubs, vm-ops-api by a
//! fake. What `wf` plans and replays through the real build engine is its own test binary (`nx_contract.rs`): it takes minutes, and only a
//! change that can move it runs it. Which target reads which file is asked of the graph in `frontend/libraries/build-graph`.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/workspace_deps.rs"]
mod workspace_deps;
#[path = "flow/ast_rules.rs"]
mod ast_rules;
#[path = "flow/cargo_inputs.rs"]
mod cargo_inputs;
#[path = "flow/check.rs"]
mod check;
#[path = "flow/ci_cache_misses.rs"]
mod ci_cache_misses;
#[path = "flow/ci_comment.rs"]
mod ci_comment;
#[path = "flow/ci_dashboard_traces.rs"]
mod ci_dashboard_traces;
#[path = "flow/ci_report.rs"]
mod ci_report;
#[path = "flow/ci_timings.rs"]
mod ci_timings;
#[path = "flow/ci_tests.rs"]
mod ci_tests;
#[path = "flow/ci_generate.rs"]
mod ci_generate;
#[path = "flow/ci_graph.rs"]
mod ci_graph;
#[path = "flow/ci_needs.rs"]
mod ci_needs;
#[path = "flow/ci_units.rs"]
mod ci_units;
#[path = "flow/shard_weights.rs"]
mod shard_weights;
#[path = "flow/ci_parallelism.rs"]
mod ci_parallelism;
#[path = "flow/ci_compiler.rs"]
mod ci_compiler;
#[path = "flow/ci_db.rs"]
mod ci_db;
#[path = "flow/ci_eas_wait.rs"]
mod ci_eas_wait;
#[path = "flow/ci_plan.rs"]
mod ci_plan;
#[path = "flow/ci_setup_cost.rs"]
mod ci_setup_cost;
#[path = "flow/ci_setup_plan.rs"]
mod ci_setup_plan;
#[path = "flow/e2e_backends.rs"]
mod e2e_backends;
#[path = "flow/workflow_steps.rs"]
mod workflow_steps;
#[path = "flow/e2e_nx_cache.rs"]
mod e2e_nx_cache;
#[path = "flow/hook_launcher.rs"]
mod hook_launcher;
#[path = "flow/build_cache.rs"]
mod build_cache;
#[path = "flow/layout.rs"]
mod layout;
#[path = "flow/library_versions.rs"]
mod library_versions;
#[path = "flow/unbounded.rs"]
mod unbounded;
#[path = "flow/waits.rs"]
mod waits;
#[path = "flow/pipeline.rs"]
mod pipeline;
#[path = "flow/publish.rs"]
mod publish;
#[path = "flow/ts_packages.rs"]
mod ts_packages;
#[path = "flow/workspace_crossings.rs"]
mod workspace_crossings;
