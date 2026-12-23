use crate::nx_rerun::{expect_flow_runs, flow_runs, warm_flow_plan};

#[test]
fn given_cached_flow_results_when_inputs_match_again_then_all_flows_replay() {
    let (workspace, plan) = warm_flow_plan();
    expect_flow_runs(&workspace, &plan, &flow_runs(&[], &[]), "unchanged inputs");
    workspace.with_edit("clis/cdp/tests/flow.rs", || {
        expect_flow_runs(
            &workspace,
            &plan,
            &flow_runs(&[], &["cdp"]),
            "a flow test source changes",
        );
    });
    expect_flow_runs(&workspace, &plan, &flow_runs(&[], &[]), "restored inputs");
}
