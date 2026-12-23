use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_planner_inputs_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "a wf crate with a flow test of its own",
            path: "clis/pipeline/src/infrastructure/ci_comment.rs",
            expected: flow_runs(&[], &["pipeline", "deploy", "wf"]),
        },
        FlowEdit {
            scenario: "the planner crate",
            path: "clis/pipeline/src/infrastructure/legs.rs",
            expected: flow_runs(&[], &["pipeline", "deploy", "wf"]),
        },
    ]);
}
