use crate::{chain_hashes::ChainHashes, nx_cache::Workspace};

#[test]
fn nx_reuses_the_t3_serve_chain_when_an_unrelated_input_changes() {
    // Given the chain's hashes in a copy of the real workspace
    let workspace = Workspace::copy();
    let chain = ChainHashes::new(&workspace);

    // When only a flow, image, compose or documentation file changes, Then the hashes stay the same
    for file in [
        "clis/t3-serve/tests/flow.rs",
        "clis/t3-serve/tests/flow/pairing.rs",
        "clis/t3-serve/Dockerfile",
        "clis/t3-serve/docker-compose.prod.yml",
        "clis/t3-serve/README.md",
    ] {
        let moved = chain.changed(file);
        assert!(moved.is_empty(), "{file} must not rerun the chain, but moves {moved:?}");
    }
}
