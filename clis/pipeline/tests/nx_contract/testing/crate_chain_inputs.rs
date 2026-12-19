use crate::nx_crates::{chain_integration, every_integration, ran, Fixture, CHAIN_NORTH, CHAIN_SOUTH};

#[test]
fn chain_integration_keys_on_its_source_tests_table_and_sets() {
    // Given a chain whose integration tasks have passed
    let f = Fixture::new();
    f.seed("integration", every_integration());

    // When each chain input changes, Then the relevant integration groups run again
    f.check_cases(
        "integration",
        vec![
            ("the chain's source", "clis/chain/src/main.rs", chain_integration()),
            ("the chain's integration test", "clis/chain/tests/integration.rs", chain_integration()),
            ("the table it names its rows from", "clis/rows/table.json", chain_integration()),
            ("the files of one of its sets", "clis/chain/tests/sets/north/case.json", ran(&[CHAIN_NORTH])),
            ("the files of another set", "clis/chain/tests/sets/south/case.json", ran(&[CHAIN_SOUTH])),
        ],
    );
}

#[test]
fn an_integration_task_replayed_from_the_cache_restores_the_trace_its_run_left() {
    // Given an integration chain that ran once and left the trace of its suites in the task's own folder
    let f = Fixture::new();
    assert_eq!(f.runs("integration"), every_integration(), "the first run runs every task");
    let records = f.ws.join(".agents/tmp/test-output");
    let traces = |dir: &std::path::Path| -> Vec<String> {
        let mut found: Vec<String> = ["chain/cargo-integration/chain-suite", "chain/cargo-integration-north/chain-suite", "chain/cargo-integration-south/chain-suite", "remote-chat-agent/test-integration/svc-suite"]
            .iter()
            .filter(|rel| dir.join(rel).join("trace.json").is_file() && dir.join(rel).join("report.json").is_file())
            .map(|rel| rel.to_string())
            .collect();
        found.sort();
        found
    };
    let written = traces(&records);
    assert!(written.contains(&"chain/cargo-integration-north/chain-suite".to_string()), "each task writes its own folder: {written:?}");
    assert!(written.contains(&"chain/cargo-integration/chain-suite".to_string()), "{written:?}");
    assert!(written.contains(&"remote-chat-agent/test-integration/svc-suite".to_string()), "a package crate's script leaves its records in the folder its outputs name: {written:?}");
    let north = std::fs::read_to_string(records.join("chain/cargo-integration-north/chain-suite/trace.json")).unwrap();
    assert!(north.contains("sets::north::"), "the group's folder holds the group's own run: {north}");

    // When the workspace loses the records (a fresh runner) and the stage runs again, every task replaying from the cache
    std::fs::remove_dir_all(&records).unwrap();
    assert_eq!(f.runs("integration"), ran(&[]), "nothing changed, nothing runs");

    // Then the cache hit restored the same traces, so the shard still has them to publish
    assert_eq!(traces(&records), written, "a replayed task restores its trace");
    assert_eq!(std::fs::read_to_string(records.join("chain/cargo-integration-north/chain-suite/trace.json")).unwrap(), north);

    // And a replay's record, which sits two levels under its suite folder (wf-mimic-<crate>/<feature>/<set>/), is restored with its report.json, the file `wf test publish` needs
    assert!(records.join("chain/cargo-integration-north/wf-mimic-chain/feature/set/report.json").is_file(), "a nested record keeps its report.json through the cache");

    // And a changed task runs again and rewrites only its own folder
    f.with_edit("clis/chain/tests/sets/north/case.json", || {
        assert_eq!(f.runs("integration"), ran(&[CHAIN_NORTH]));
        assert_eq!(traces(&records), written);
    });
}
