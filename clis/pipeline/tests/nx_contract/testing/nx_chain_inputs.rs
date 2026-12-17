use crate::nx_cache::{last_line, Workspace};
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
fn nx_reruns_the_t3_serve_chain_exactly_when_a_file_the_chain_builds_or_reads_changed() {
    // Given this repository's files with the hashes Nx computes for the chain's tasks (the rest and one replay per feature)
    let w = Workspace::copy();
    let hash = || {
        let targets = "cargo-integration,replay-t3-core-attachments,replay-t3-core-core_http:1,replay-t3-core-core_http:2,replay-t3-core-core_orchestration:1,replay-t3-core-core_orchestration:2,replay-t3-core-core_orchestration:3,replay-t3-core-core_server,replay-t3-core-preview,replay-t3-core-pull_requests:1,replay-t3-core-pull_requests:2,replay-t3-core-schedules,replay-t3-core-terminal,replay-t3-core-vcs,replay-t3-core-workspace";
        let r = w.wf(&["test", "drift", "--projects", "crate-t3-serve", "--targets", targets], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        last_line(&r)["hashes"].clone()
    };
    let before = hash();
    // the tasks whose hash differs once the file is edited
    let moved_tasks = |file: &str| {
        let mut after = serde_json::Value::Null;
        if file.ends_with(".toml") {
            w.with_replace(file, "edition = \"2021\"", "edition = \"2021\" ", || after = hash());
        } else {
            w.with_edit(file, || after = hash());
        }
        before.as_object().unwrap().iter().filter(|(task, h)| after.get(task.as_str()) != Some(h)).map(|(task, _)| task.clone()).collect::<Vec<_>>()
    };
    let moves = |file: &str| !moved_tasks(file).is_empty();

    // When a file the binary is built from or the chain runs on changes, Then the task hashes differently
    let rerun = [
        "clis/t3-serve/contracts/src/domain/payload.rs",
        "clis/t3-serve/contracts/src/domain/scopes.rs",
        "clis/t3-serve/http/src/lib.rs",
        "clis/t3-serve/src/lib.rs",
        "clis/t3-serve/tests/integration.rs",
        "clis/t3-serve/tests/integration/rig.rs",
        "clis/t3-serve/tests/flow/support/mod.rs",
        "clis/t3-serve/Cargo.toml",
        "docs/plans/rca-parity/coverage/t3-methods.json",
        "tooling/t3-conformance/t3-pin.json",
    ];
    for file in rerun {
        assert!(moves(file), "{file} must rerun the chain");
    }
    // And so does every file the chain's code reads by a path of its own
    let read = t3_serve_files_the_chain_reads(&w);
    assert!(read.len() >= 3, "{read:?}");
    for file in &read {
        assert!(moves(file), "{file} is read by the chain but is no input of its task");
    }

    // When a file only the flow tests, the image or the compose file use changes, Then it hashes the same
    for file in ["clis/t3-serve/tests/flow.rs", "clis/t3-serve/tests/flow/pairing.rs", "clis/t3-serve/Dockerfile", "clis/t3-serve/docker-compose.prod.yml", "clis/t3-serve/README.md"] {
        let moved = moved_tasks(file);
        assert!(moved.is_empty(), "{file} must not rerun the chain, but moves {moved:?}");
    }
}
