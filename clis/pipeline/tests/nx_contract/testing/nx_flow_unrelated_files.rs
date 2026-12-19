use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_unrelated_files_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "a TypeScript library",
            path: "tooling/browser-harness/src/core/contracts.ts",
            expected: flow_runs(&[], &[]),
        },
        FlowEdit {
            scenario: "a doc",
            path: "docs/plans/nx-cache/plan.md",
            expected: flow_runs(&[], &[]),
        },
    ]);
}
