#[test]
fn given_warm_flow_tasks_when_a_case_changes_then_only_its_consumers_rerun() {
    crate::nx_rerun::rerun_flow_cases(2);
}
