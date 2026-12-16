//! One third of the table of pushes `deploy_legs::push_cases` checks (the table is cut round-robin so each third is a unit of its own).

#[test]
fn given_a_third_of_the_one_file_pushes_when_each_is_planned_then_exactly_the_legs_built_from_it_ship_and_the_update_is_published_when_the_app_bundles_it() {
    crate::deploy_legs::push_cases(1, 3);
}
