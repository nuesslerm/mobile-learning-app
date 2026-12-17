use crate::{chain_hashes::ChainHashes, nx_cache::Workspace};

#[test]
fn nx_reruns_the_t3_serve_chain_when_a_build_input_changes() {
    // Given the chain's hashes in a copy of the real workspace
    let workspace = Workspace::copy();
    let chain = ChainHashes::new(&workspace);

    // When each build input changes, Then at least one chain task receives a new hash
    for file in [
        "clis/t3-serve/contracts/src/domain/payload.rs",
        "clis/t3-serve/contracts/src/domain/scopes.rs",
        "clis/t3-serve/http/src/lib.rs",
        "clis/t3-serve/src/lib.rs",
        "clis/t3-serve/Cargo.toml",
    ] {
        assert!(!chain.changed(file).is_empty(), "{file} must rerun the chain");
    }
}
