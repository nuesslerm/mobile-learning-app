use crate::{chain_hashes::ChainHashes, nx_cache::Workspace};
use std::{collections::BTreeSet, path::Path};

/// The repo-relative files the t3-serve chain names through `concat!(env!("CARGO_MANIFEST_DIR"), "/<path>")`, a directory as one file in it.
fn t3_serve_files_the_chain_reads(w: &Workspace) -> BTreeSet<String> {
    let krate = Path::new("clis/t3-serve");
    let mut found = BTreeSet::new();
    for dir in ["tests/integration", "tests/flow/support"] {
        for entry in std::fs::read_dir(w.path(&krate.join(dir).display().to_string())).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap();
            for part in text.split("env!(\"CARGO_MANIFEST_DIR\"), \"").skip(1) {
                let mut at = krate.to_path_buf();
                for c in Path::new(part.split('"').next().unwrap().trim_start_matches('/')).components() {
                    match c {
                        std::path::Component::ParentDir => {
                            at.pop();
                        }
                        c => at.push(c),
                    }
                }
                let mut file = w.path(&at.display().to_string());
                while file.is_dir() {
                    file = std::fs::read_dir(&file).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file() || p.is_dir()).min().unwrap();
                }
                found.insert(file.strip_prefix(w.dir.path()).unwrap().display().to_string());
            }
        }
    }
    found
}

#[test]
fn nx_reruns_the_t3_serve_chain_when_a_referenced_file_changes() {
    // Given the chain's hashes and files in its test code's manifest-relative references
    let w = Workspace::copy();
    let chain = ChainHashes::new(&w);
    let read = t3_serve_files_the_chain_reads(&w);
    assert!(read.len() >= 3, "{read:?}");

    // When each referenced file changes, Then at least one chain task receives a new hash
    for file in &read {
        assert!(!chain.changed(file).is_empty(), "{file} is read by the chain but is no input of its task");
    }
}
