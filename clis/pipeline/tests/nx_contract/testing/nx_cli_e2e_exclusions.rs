use crate::cli_e2e_fixture::{CliE2eFixture, RCA_GROUPS};

#[test]
fn nx_reuses_cli_e2e_modules_when_their_inputs_match() {
    // Given that both generated groups have cached results
    let fixture = CliE2eFixture::seeded();
    fixture.expect_runs(&[], "unchanged inputs");

    // When flow code or docs change, Then both groups still replay
    for file in ["clis/rca/tests/flow/ask.rs", "docs/plans/nx-cache/plan.md"] {
        fixture.expect_after_edit(file, &[]);
    }

    // When a real input changes and is restored, Then the original results replay again
    fixture.expect_after_edit("clis/rca/tests/e2e_support/shared.rs", &RCA_GROUPS);
    fixture.expect_runs(&[], "restored inputs");
}
