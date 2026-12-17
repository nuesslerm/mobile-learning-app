use crate::support::deploy_legs::check_pushes;

#[test]
fn test_and_tooling_edits_outside_the_build_select_no_images() {
    check_pushes(&[
        ("a wire contract crate's recorded exchanges, which only tests read", "libraries/agent-api/exec-fs/tests/fixtures/read_file.json", &[], false),
        ("the Orca mobile bundle's mimic driver, an example of map-mobile that wf-mimic replays", "clis/orca-serve/map-mobile/examples/mimic_orca_bundle.rs", &[], false),
        ("the Orca chain's integration test of the mobile bundle replay", "clis/orca-serve/tests/integration/mimic_x2.rs", &[], false),
        ("the Orca oracle's integration test of the dual-target replay", "clis/orca-serve/tests/integration/mimic_x6.rs", &[], false),
        ("the Orca oracle's cassette", "clis/orca-serve/cassettes/orca-v1.4.259-files/cassette.json", &[], false),
        ("the agent.threads contract's recorded exchanges", "libraries/agent-api/agent-api-agent/tests/fixtures/thread.get.json", &[], false),
        ("the agent.threads contract's recorded events", "libraries/agent-api/agent-api-agent/tests/fixtures/thread-events.jsonl", &[], false),
        ("the wire crate's integration test, which runs the wf-mimic binary and is no image's input", "libraries/agent-api/agent-api-proto/tests/integration.rs", &[], false),
        ("the wire crate's example, the driver that test replays", "libraries/agent-api/agent-api-proto/examples/mimic_driver.rs", &[], false),
        ("the test kit's recordings", "libraries/agent-api/exec-testkit/cassettes/exec-recordings/interactions.jsonl", &[], false),
        ("the T3 server's imported cassettes, read by its tests only", "clis/t3-serve/cassettes/t3-v0.1.6/interactions.jsonl", &[], false),
        ("the Nx config", "nx.json", &[], false),
        ("an e2e test case", "e2e/editor-typing.lua", &[], false),
        ("a doc", "docs/plans/nx-cache/plan.md", &[], false),
    ]);
}
