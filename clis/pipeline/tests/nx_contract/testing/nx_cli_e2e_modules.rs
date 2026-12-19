use crate::cli_e2e_fixture::{CliE2eFixture, RCA_GROUPS};

#[test]
fn nx_reruns_cli_e2e_modules_for_their_own_suite_inputs() {
    // Given that both generated groups have cached results
    let fixture = CliE2eFixture::seeded();

    // When one group changes, Then only that group runs again
    for group in RCA_GROUPS {
        fixture.expect_after_edit(&format!("clis/rca/tests/e2e_units/testing/{group}.rs"), &[group]);
    }
    // When a shared suite file changes, Then both groups run again
    for file in ["clis/rca/tests/e2e_support/shared.rs", "clis/rca/tests/e2e.rs", "clis/rca/tests/flow/support/mod.rs"] {
        fixture.expect_after_edit(file, &RCA_GROUPS);
    }
}
