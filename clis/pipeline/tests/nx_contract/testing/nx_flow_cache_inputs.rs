use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_cache_inputs_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "the bucket crate the publisher and the planner build on",
            path: "clis/wf-bucket/src/infrastructure/cache_runs.rs",
            expected: flow_runs(&[], &["harness-flow", "wf-bucket", "wf-bench", "wf-harness", "pipeline", "deploy", "wf"]),
        },
        FlowEdit {
            scenario: "an Nx plugin (pipeline's flow tests hold this contract, its dependants' hashes do not)",
            path: "tooling/nx/lua.ts",
            expected: flow_runs(&[], &["pipeline"]),
        },
    ]);
}
