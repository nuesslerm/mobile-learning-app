//! One third of the rerun cases `nx_rerun::rerun_cases` checks.

#[test]
fn given_a_third_of_the_edits_when_each_is_run_through_nx_then_exactly_the_tasks_built_from_it_rerun_and_the_rest_replay() {
    crate::nx_rerun::rerun_cases(2, 3);
}
