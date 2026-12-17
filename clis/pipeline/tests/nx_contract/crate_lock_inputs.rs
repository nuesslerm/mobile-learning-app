use crate::nx_crates::{checks, every_check, every_flow, ran, Fixture, Ran, ALPHA, BETA, CHAIN_FLOW, KIT_FLOW, SVC_FLOW, TOOL_REST};

#[test]
fn a_rust_task_keys_on_the_lockfile_entries_its_crate_reaches_and_on_the_whole_file_when_it_cannot_read_it() {
    // Given every flow and check task passed once
    let f = Fixture::new();
    f.seed("flow", every_flow());
    f.seed("rust-checks", every_check());
    let lockfile = |file: &str, from: &str, to: &str, stage: &str, expected: Ran| f.with_replace(file, from, to, || assert_eq!(f.runs(stage), expected, "{stage}: {file} {from} -> {to}"));

    // When a registry crate only tool-alpha uses moves, Then the tasks of tool-alpha and of tool, which builds it, run; kit's do not
    lockfile("clis/Cargo.lock", "checksum = \"aaa\"", "checksum = \"aab\"", "flow", ran(&[TOOL_REST, ALPHA, BETA]));
    lockfile("clis/Cargo.lock", "checksum = \"aaa\"", "checksum = \"aab\"", "rust-checks", checks(&[], &["tool-alpha", "tool"]));
    // When kit's registry crate moves, Then kit's tasks run, and tool's, which builds kit
    lockfile("clis/Cargo.lock", "checksum = \"bbb\"", "checksum = \"bbc\"", "flow", ran(&[KIT_FLOW, TOOL_REST, ALPHA, BETA]));
    lockfile("clis/Cargo.lock", "checksum = \"bbb\"", "checksum = \"bbc\"", "rust-checks", checks(&["kit"], &["kit", "tool"]));
    // When the lockfile no longer parses, Then every task of its workspace runs: a slice it cannot read is the whole file
    lockfile("clis/Cargo.lock", "[[package]]", "[[package", "flow", ran(&[KIT_FLOW, CHAIN_FLOW, TOOL_REST, ALPHA, BETA]));
    lockfile("clis/Cargo.lock", "[[package]]", "[[package", "rust-checks", checks(&["kit"], &["kit", "assets-gen", "chain", "tool", "tool-alpha"]));
    // When only a comment of the lockfile changes, Then nothing runs
    f.check_cases("flow", vec![("a comment in the lockfile", "clis/Cargo.lock", ran(&[]))]);
    // When the service's registry crate moves, Then the package's flow suite and its crates' checks run
    lockfile("backend/svc/Cargo.lock", "checksum = \"eee\"", "checksum = \"eef\"", "flow", ran(&[SVC_FLOW]));
    lockfile("backend/svc/Cargo.lock", "checksum = \"eee\"", "checksum = \"eef\"", "rust-checks", checks(&["svc-core"], &["svc-core", "svc"]));
}
