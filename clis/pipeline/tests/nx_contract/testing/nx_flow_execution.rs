use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_remote_execution_inputs_change_then_only_the_affected_flows_rerun(
) {
    check_flow_edits(&[
        FlowEdit {
            scenario: "the VM crate every caller of vm-ops-api builds",
            path: "clis/wf-tailnet/src/infrastructure/tailnet.rs",
            expected: flow_runs(
                &[],
                &[
                    "harness-flow",
                    "wf-tailnet",
                    "rca",
                    "wf-bench",
                    "wf-harness",
                    "wf-login",
                    "pipeline",
                    "deploy",
                    "wf",
                ],
            ),
        },
        FlowEdit {
            scenario: "the crate of `wf rca ask` and the worker",
            path: "clis/rca/src/infrastructure/dispatch.rs",
            expected: flow_runs(&[], &["rca", "wf-bench", "wf"]),
        },
    ]);
}
