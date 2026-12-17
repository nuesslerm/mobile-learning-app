#[test]
fn given_the_second_half_of_share_one_when_pushes_are_planned_then_expected_legs_and_updates_are_selected() {
    crate::deploy_legs::push_cases(3, 6);
}
