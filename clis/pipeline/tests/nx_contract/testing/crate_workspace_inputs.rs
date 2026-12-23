use crate::nx_crates::{every_integration, ran, Fixture, Ran, SVC_INTEGRATION};

#[test]
fn chain_integration_keys_on_the_service_binary_and_its_workspace() {
    // Given a chain whose integration tasks run the service from another workspace
    let f = Fixture::new();
    f.seed("integration", every_integration());

    // When a service input changes, Then only the integration tasks that read it run again
    f.check_cases(
        "integration",
        vec![
            ("the service binary's source, in another workspace", "backend/svc/rs/src/main.rs", every_integration()),
            ("a crate the service builds", "backend/svc/core/src/lib.rs", every_integration()),
            ("the service workspace's manifest", "backend/svc/Cargo.toml", every_integration()),
            ("the service workspace's cargo config", "backend/svc/.cargo/config.toml", every_integration()),
            ("a file only the service's flow tests read", "backend/svc/tests/fixtures/session.json", ran(&[])),
            ("the service's own integration test, which the chain does not build", "backend/svc/rs/tests/integration.rs", ran(&[SVC_INTEGRATION])),
        ],
    );
    // And a registry crate the service reaches moving in its workspace's lockfile reruns the chain too
    f.with_replace("backend/svc/Cargo.lock", "checksum = \"eee\"", "checksum = \"eef\"", || assert_eq!(f.runs("integration"), every_integration(), "the service's lockfile slice"));
    assert_eq!(f.runs("integration"), ran(&[]), "once the lockfile is back, everything replays");
}

#[test]
fn chain_and_service_integration_key_on_the_helper_and_its_workspace() {
    // Given the chain and the service run a helper from a third workspace
    let f = Fixture::new();
    f.seed("integration", every_integration());

    // When helper inputs change, Then only the relevant integration tasks run again
    f.check_cases(
        "integration",
        vec![
            ("the helper's source, in a third workspace", "libraries/helper/src/main.rs", every_integration()),
            ("that workspace's manifest", "libraries/Cargo.toml", every_integration()),
            ("that workspace's cargo config", "libraries/.cargo/config.toml", every_integration()),
        ],
    );
    let third = |from: &str, to: &str, expected: Ran| f.with_replace("libraries/Cargo.lock", from, to, || assert_eq!(f.runs("integration"), expected, "the third workspace's lockfile: {from}"));
    third("checksum = \"ccc\"", "checksum = \"ccd\"", every_integration());
    third("checksum = \"ddd\"", "checksum = \"dde\"", ran(&[]));
}
