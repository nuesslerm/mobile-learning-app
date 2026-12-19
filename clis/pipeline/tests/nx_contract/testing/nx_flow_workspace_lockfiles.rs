use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_other_workspace_lockfiles_change_then_only_the_affected_flows_rerun(
) {
    check_flow_edits(&[
        FlowEdit {
            scenario: "the libraries' lockfile, also read by the deployment fixture",
            path: "libraries/Cargo.lock",
            expected: flow_runs(&[], &["rca-core", "rca-ladder", "deploy"]),
        },
        FlowEdit {
            scenario: "the service-kit workspace lockfile, read by deployment tests for excluded build inputs",
            path: "backend/Cargo.lock",
            expected: flow_runs(&[], &["deploy"]),
        },
    ]);
}
