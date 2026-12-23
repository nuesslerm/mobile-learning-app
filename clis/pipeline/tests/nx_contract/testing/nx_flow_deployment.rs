use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_deployment_inputs_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "the crate of `wf ship` and `wf check --deployed`",
            path: "clis/deploy/src/infrastructure/ship_eas.rs",
            expected: flow_runs(&[], &["deploy", "wf"]),
        },
        FlowEdit {
            scenario: "the crate of the `wf vm` verbs",
            path: "clis/deploy/src/infrastructure/vm_logs.rs",
            expected: flow_runs(&[], &["deploy", "wf"]),
        },
    ]);
}
