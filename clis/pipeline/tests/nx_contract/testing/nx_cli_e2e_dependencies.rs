use crate::cli_e2e_fixture::{CliE2eFixture, RCA_GROUPS};

#[test]
fn nx_reruns_both_cli_e2e_modules_when_a_dependency_changes() {
    // Given that both generated groups have cached results
    let fixture = CliE2eFixture::seeded();

    // When an application or Cargo dependency changes, Then both groups run again
    for file in [
        "clis/rca/src/infrastructure/dispatch_run.rs",
        "clis/rca/src/infrastructure/rca_client.rs",
        "clis/rca/src/infrastructure/worker_run.rs",
        "clis/Cargo.lock",
        "clis/wf-kit/src/infrastructure/args.rs",
    ] {
        fixture.expect_after_edit(file, &RCA_GROUPS);
    }
}
