use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_flow_test_sources_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "one crate's flow test",
            path: "clis/cdp/tests/flow.rs",
            expected: flow_runs(&[], &["cdp"]),
        },
        FlowEdit {
            scenario: "the flow test of a crate inside a service",
            path: "backend/leetcode-backend/service/tests/flow.rs",
            expected: flow_runs(&["@app/leetcode-backend"], &[]),
        },
    ]);
}
