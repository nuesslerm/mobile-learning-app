use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_operator_tool_inputs_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "the crate of `wf bench`",
            path: "clis/wf-bench/src/infrastructure/bench.rs",
            expected: flow_runs(&[], &["wf-bench", "wf"]),
        },
        FlowEdit {
            scenario: "the secrets crate every wf crate that reads a value builds",
            path: "clis/secrets/src/infrastructure/secrets/util.rs",
            expected: flow_runs(
                &[],
                &[
                    "agent-config-sync",
                    "harness-flow",
                    "knowledge",
                    "secrets",
                    "rca",
                    "wf-bench",
                    "wf-bucket",
                    "wf-harness",
                    "wf-login",
                    "pipeline",
                    "deploy",
                    "wf-tailnet",
                    "wf",
                ],
            ),
        },
    ]);
}
