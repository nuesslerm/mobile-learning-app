use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_shared_flow_test_doubles_change_then_only_the_affected_flows_rerun(
) {
    check_flow_edits(&[FlowEdit {
        scenario: "a double the flow tests share (in src, so its users rerun)",
        path: "clis/wf-testkit/src/testing/stubs.rs",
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
    }]);
}
