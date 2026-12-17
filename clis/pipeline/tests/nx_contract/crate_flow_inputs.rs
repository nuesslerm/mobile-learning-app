use crate::nx_crates::{checks, every_check, every_flow, every_integration, ran, Fixture, Ran, ALPHA, BETA, HELPER_FLOW, SVC_FLOW, TOOL_REST};

#[test]
fn a_flow_test_keys_on_the_crates_it_uses() {
    // Given tool's flow groups and the service's flow and integration suites run the helper binary of another workspace
    let f = Fixture::new();
    f.seed("flow", every_flow());
    f.seed("integration", every_integration());
    f.seed("rust-checks", every_check());
    let users = ran(&[HELPER_FLOW, TOOL_REST, ALPHA, BETA, SVC_FLOW]);

    // When a file helper builds from changes, Then every flow suite that uses it runs
    f.check_cases(
        "flow",
        vec![
            ("the used crate's source", "libraries/helper/src/main.rs", users.clone()),
            ("the used crate's manifest", "libraries/helper/Cargo.toml", users.clone()),
            ("its workspace manifest", "libraries/Cargo.toml", users.clone()),
            ("its workspace's cargo config", "libraries/.cargo/config.toml", users.clone()),
            ("the used crate's own flow test", "libraries/helper/tests/flow.rs", ran(&[HELPER_FLOW])),
        ],
    );
    let lockfile = |from: &str, to: &str, stage: &str, expected: Ran| f.with_replace("libraries/Cargo.lock", from, to, || assert_eq!(f.runs(stage), expected, "{stage}: {from} -> {to}"));
    lockfile("checksum = \"ccc\"", "checksum = \"ccd\"", "flow", users.clone());
    lockfile("checksum = \"ddd\"", "checksum = \"dde\"", "flow", ran(&[]));
    // And the integration suites that run it too (the service's, and the chain's, which names it for itself), while the users' clippy and unit tasks do not: they build no helper
    f.check_cases("integration", vec![("the used crate's source", "libraries/helper/src/main.rs", every_integration())]);
    f.check_cases("rust-checks", vec![("the used crate's source", "libraries/helper/src/main.rs", checks(&[], &["helper"]))]);
}
