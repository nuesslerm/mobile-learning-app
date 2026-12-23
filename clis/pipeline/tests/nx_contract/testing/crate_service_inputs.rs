use crate::nx_crates::{checks, every_check, every_flow, every_integration, ran, Fixture, SVC_FLOW, SVC_INTEGRATION};

#[test]
fn service_flow_keys_on_the_crates_and_files_it_uses() {
    // Given a service workspace whose flow tasks have passed
    let f = Fixture::new();
    f.seed("flow", every_flow());

    // When each file changes, Then only the tasks that read it run again
    f.check_cases(
        "flow",
        vec![
            ("the service crate's source", "backend/svc/rs/src/main.rs", ran(&[SVC_FLOW])),
            ("a crate of the package the service builds", "backend/svc/core/src/lib.rs", ran(&[SVC_FLOW])),
            ("the service's flow test", "backend/svc/rs/tests/flow.rs", ran(&[SVC_FLOW])),
            ("the fixtures its flow tests declare", "backend/svc/tests/fixtures/session.json", ran(&[SVC_FLOW])),
            ("the workspace's cargo config", "backend/svc/.cargo/config.toml", ran(&[SVC_FLOW])),
            ("the workspace manifest", "backend/svc/Cargo.toml", ran(&[SVC_FLOW])),
            ("a TypeScript e2e test of the package, which no flow test reads", "backend/svc/tests/e2e/app.test.ts", ran(&[])),
            ("the package's Dockerfile", "backend/svc/Dockerfile", ran(&[])),
        ],
    );
}

#[test]
fn service_integration_keys_on_its_binaries_and_tests() {
    // Given a service workspace whose integration tasks have passed
    let f = Fixture::new();
    f.seed("integration", every_integration());

    // When each file changes, Then only its consumers' integration jobs run again
    f.check_cases(
        "integration",
        vec![
            ("the service crate's source, which the chain's integration tests run too", "backend/svc/rs/src/main.rs", every_integration()),
            ("the service's integration test", "backend/svc/rs/tests/integration.rs", ran(&[SVC_INTEGRATION])),
            ("the fixtures the flow tests declare", "backend/svc/tests/fixtures/session.json", ran(&[])),
            ("a TypeScript e2e test of the package", "backend/svc/tests/e2e/app.test.ts", ran(&[])),
        ],
    );
}

#[test]
fn service_crates_have_checks_keyed_by_their_inputs() {
    // Given a service workspace whose crate checks have passed
    let f = Fixture::new();
    f.seed("rust-checks", every_check());

    // When each file changes, Then only the checks that read it run again
    f.check_cases(
        "rust-checks",
        vec![
            ("a crate the service builds", "backend/svc/core/src/lib.rs", checks(&["svc-core"], &["svc-core", "svc"])),
            ("the service's flow test (clippy lints every target)", "backend/svc/rs/tests/flow.rs", checks(&[], &["svc"])),
            ("the fixtures the flow tests declare", "backend/svc/tests/fixtures/session.json", ran(&[])),
            ("the workspace's cargo config", "backend/svc/.cargo/config.toml", checks(&["svc-core"], &["svc-core", "svc"])),
        ],
    );
}
