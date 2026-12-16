//! The push test after its table of cases (`deploy_legs::push_tail`).

#[test]
fn given_a_patched_package_the_ci_outputs_the_services_lockfiles_and_a_broken_pnpm_workspace_when_planned_then_the_right_legs_ship_and_the_update_says_why() {
    crate::deploy_legs::push_tail();
}
