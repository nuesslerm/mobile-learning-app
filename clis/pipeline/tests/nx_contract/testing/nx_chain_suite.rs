use crate::{chain_hashes::ChainHashes, nx_cache::Workspace};

#[test]
fn nx_reruns_the_t3_serve_chain_when_its_test_suite_changes() {
    // Given the chain's hashes in a copy of the real workspace
    let workspace = Workspace::copy();
    let chain = ChainHashes::new(&workspace);

    // When the entry point, test support, or configuration changes, Then the chain reruns
    for file in [
        "clis/t3-serve/tests/integration.rs",
        "clis/t3-serve/tests/integration/rig.rs",
        "clis/t3-serve/tests/flow/support/mod.rs",
        "docs/plans/rca-parity/coverage/t3-methods.json",
        "tooling/t3-conformance/t3-pin.json",
    ] {
        assert!(!chain.changed(file).is_empty(), "{file} must rerun the chain");
    }
}
