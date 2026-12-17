use crate::nx_cache::{last_line, Workspace};

#[test]
fn nx_reruns_only_the_replay_of_the_mapping_crate_that_changed() {
    // Given the hashes Nx computes for every replay task of orca-serve (one per mapping crate) in this repository's files
    let w = Workspace::copy();
    let hash = || {
        let targets = "replay-orca-core:1,replay-orca-core:2,replay-orca-map-accounts,replay-orca-map-git,replay-orca-map-terminal,replay-orca-map-workspace";
        let r = w.wf(&["test", "drift", "--projects", "crate-orca-serve", "--targets", targets], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        last_line(&r)["hashes"].clone()
    };
    let before = hash();
    let moved = |file: &str| {
        let mut after = serde_json::Value::Null;
        w.with_edit(file, || after = hash());
        let mut tasks: Vec<String> = before.as_object().unwrap().iter().filter(|(task, h)| after.get(task.as_str()) != Some(h)).map(|(task, _)| task_name(task)).collect();
        tasks.sort();
        tasks.dedup();
        tasks
    };
    // When a file of the git mapping crate changes, Then only the git replay hashes differently
    assert_eq!(moved("clis/orca-serve/map-git/src/lib.rs"), ["replay-orca-map-git"]);
    // And a file of the workspace mapping crate moves its own replay and those of the crates that depend on it (git and terminal here), and no other
    assert_eq!(moved("clis/orca-serve/map-workspace/src/lib.rs"), ["replay-orca-map-git", "replay-orca-map-terminal", "replay-orca-map-workspace"]);
    // And an edit of a cassette moves every replay, and the candidate's wiring does too
    assert_eq!(moved("clis/orca-serve/cassettes/orca-v1.4.259-recorded/known-gaps.json").len(), 5);
    assert_eq!(moved("clis/orca-serve/src/infrastructure/wiring.rs").len(), 5);
    assert_eq!(moved("clis/orca-serve/core/src/lib.rs").len(), 5);
}

/// `crate-x:replay-y:2` is the feature `replay-y`: the slices of a feature move together.
fn task_name(task: &str) -> String {
    let target = task.split_once(':').map_or(task, |(_, t)| t);
    target.rsplit_once(':').map_or(target, |(t, _)| t).to_string()
}

#[test]
fn nx_reruns_only_the_replays_of_the_t3_features_whose_files_changed() {
    // Given the hashes of t3-core's replay tasks
    let w = Workspace::copy();
    let hash = || {
        let targets = "replay-t3-core-core_http:1,replay-t3-core-core_http:2,replay-t3-core-core_orchestration:1,replay-t3-core-core_orchestration:2,replay-t3-core-core_orchestration:3,replay-t3-core-core_server,replay-t3-core-terminal,replay-t3-core-vcs,replay-t3-core-pull_requests:1,replay-t3-core-pull_requests:2";
        let r = w.wf(&["test", "drift", "--projects", "crate-t3-serve", "--targets", targets], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        last_line(&r)["hashes"].clone()
    };
    let before = hash();
    let moved = |file: &str| {
        let mut after = serde_json::Value::Null;
        w.with_edit(file, || after = hash());
        let mut tasks: Vec<String> = before.as_object().unwrap().iter().filter(|(task, h)| after.get(task.as_str()) != Some(h)).map(|(task, _)| task_name(task)).collect();
        tasks.sort();
        tasks.dedup();
        tasks
    };
    // When the terminal usecase changes, Then the terminal replay and the features without files (core_*) rerun, and no other
    assert_eq!(moved("clis/t3-serve/core/src/application/usecases/terminal.rs"), ["replay-t3-core-core_http", "replay-t3-core-core_orchestration", "replay-t3-core-core_server", "replay-t3-core-terminal"]);
    // And a file two features name moves both, and a file no feature names moves every one
    assert_eq!(moved("clis/t3-serve/core/src/application/usecases/pr_checkout.rs"), ["replay-t3-core-core_http", "replay-t3-core-core_orchestration", "replay-t3-core-core_server", "replay-t3-core-pull_requests", "replay-t3-core-vcs"]);
    assert_eq!(moved("clis/t3-serve/core/src/application/rpc/mod.rs").len(), 6);
}
