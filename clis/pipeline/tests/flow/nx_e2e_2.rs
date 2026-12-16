//! One part of the e2e cases `nx_rerun::e2e_cases` checks.

#[test]
fn given_a_part_of_the_edits_when_each_is_planned_for_the_e2e_tests_then_exactly_the_tests_that_read_it_run() {
    crate::nx_rerun::e2e_cases(Some((1, 2)), false);
}
