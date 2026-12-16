//! The Nx cache's planning contract for crates and e2e groups: which crates' flow tests a change plans, one entry per e2e group,
//! and what reruns in the t3-serve chain and its replays. Split from `nx_cache.rs` so the halves are units the shards deal out separately.
use crate::nx_cache::{last_line, package_plan, ran, set, write_script, Workspace, HARNESS};
use crate::support::repo_root;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// The crates with flow tests that build `on`, directly or through other workspace crates, read from `cargo metadata` rather than listed by hand.
fn workspace_packages() -> Vec<Value> {
    let out = Command::new("cargo").args(["metadata", "--format-version", "1", "--no-deps", "--offline", "--manifest-path"]).arg(repo_root().join("clis/Cargo.toml")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
    meta["packages"].as_array().unwrap().clone()
}

fn build_closure(packages: &[Value], on: &str) -> BTreeSet<String> {
    let mut built: BTreeSet<String> = BTreeSet::from([on.to_string()]);
    while let Some(next) = packages.iter().find(|p| !built.contains(p["name"].as_str().unwrap()) && p["dependencies"].as_array().unwrap().iter().any(|d| built.contains(d["name"].as_str().unwrap()))) {
        built.insert(next["name"].as_str().unwrap().to_string());
    }
    built
}

fn crates_that_build(on: &str) -> Vec<String> {
    let packages = workspace_packages();
    let built = build_closure(&packages, on);
    packages.iter().filter(|p| p["name"] != on && built.contains(p["name"].as_str().unwrap()) && Path::new(p["manifest_path"].as_str().unwrap()).with_file_name("tests").join("flow.rs").exists()).map(|p| p["name"].as_str().unwrap().to_string()).collect()
}

/// The crates whose flow tests run a binary built from `on` (`[package.metadata.flow] uses`) without depending on it, as the plan words them.
fn flow_runners_of(on: &str) -> BTreeSet<String> {
    let packages = workspace_packages();
    let built = build_closure(&packages, on);
    packages
        .iter()
        .filter(|p| !built.contains(p["name"].as_str().unwrap()))
        .filter_map(|p| {
            let uses = p["metadata"]["flow"]["uses"].as_array()?;
            let used = uses.iter().filter_map(Value::as_str).find(|u| built.contains(*u))?;
            Some(format!("{} its flow tests run {used}", p["name"].as_str()?))
        })
        .collect()
}

#[test]
fn a_change_in_a_wf_crate_plans_the_flow_tests_of_exactly_the_crates_that_build_it() {
    // Given this repository's files as a git checkout
    let w = Workspace::copy();
    let git = |args: &[&str]| crate::support::git_command().args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(w.dir.path()).output().unwrap();
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    assert!(git(&["commit", "-q", "-m", "The copy"]).status.success());
    // And the crate flow tests a commit that changes `file` would plan, by crate and reason
    let plan_of = |file: &str| -> Value {
        let head = || String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout).trim().to_string();
        let (base, mut planned) = (head(), Value::Null);
        w.with_edit(file, || {
            assert!(git(&["add", file]).status.success());
            let sha = w.commit("Change one file");
            let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
            assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
            planned = last_line(&r);
        });
        planned
    };
    let planned = |file: &str| -> BTreeSet<String> { plan_of(file)["stages"]["flow-tests"].as_array().unwrap().iter().filter_map(|t| Some(format!("{} {}", t["crate"].as_str()?, t["why"][0].as_str()?))).collect() };
    let dependants = |on: &str, names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| format!("{n} depends on {on} (cargo)")).collect() };
    let with = |mut a: BTreeSet<String>, b: &[&str]| -> BTreeSet<String> {
        a.extend(b.iter().map(|s| s.to_string()));
        a
    };

    // When a file of the kit, the secrets crate or the shared doubles changes, Then every crate with tests is planned, which is every
    // one that builds it, the planner and the bucket through the crates they depend on
    let (builds_kit, builds_testkit) = (crates_that_build("wf-kit"), crates_that_build("wf-testkit"));
    // Which dependency the plan names as the reason depends on the graph's order (a crate reaches the kit through another), so the crates are compared
    let crate_of = |plan: BTreeSet<String>| -> BTreeSet<String> { plan.into_iter().filter_map(|entry| entry.split(' ').next().map(str::to_string)).collect() };
    assert_eq!(crate_of(planned("clis/wf-kit/src/infrastructure/args.rs")), crate_of(with(dependants("wf-kit", &builds_kit.iter().map(String::as_str).collect::<Vec<_>>()), &flow_runners_of("wf-kit").iter().map(String::as_str).collect::<Vec<_>>())));
    // The crates that build the shared doubles, and the ones whose flow tests run a binary built from them
    let expected: BTreeSet<String> = builds_testkit.iter().cloned().chain(flow_runners_of("wf-testkit").into_iter().filter_map(|entry| entry.split(' ').next().map(str::to_string))).collect();
    assert_eq!(crate_of(planned("clis/wf-testkit/src/testing/stubs.rs")), expected);
    // The crates the plan names for the secrets, VM and bucket crates: compared by crate, as which dependency is named as the reason depends on the graph's order
    let by_crate = |file: &str, names: &[&str]| -> Option<String> {
        let (got, want) = (crate_of(planned(file)), names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>());
        (got != want).then(|| format!("{file}\n  got      {got:?}\n  expected {want:?}"))
    };
    let wrong: Vec<String> = [
        by_crate("clis/secrets/src/infrastructure/secrets/util.rs", &["secrets", "agent-config-sync", "rca", "wf-bucket", "wf-lib", "wf-login", "deploy", "wf-tailnet", "wf", "pipeline", "wf-harness", "harness-flow", "wf-bench", "wf-mimic", "orca-map-mobile"]),
        by_crate("clis/wf-tailnet/src/vm_exec.rs", &["wf-tailnet", "rca", "wf-bench", "wf-harness", "wf-login", "pipeline", "deploy", "wf", "harness-flow"]),
        by_crate("clis/wf-bucket/src/infrastructure/cache_runs.rs", &["wf-bucket", "pipeline", "deploy", "wf", "wf-harness", "harness-flow", "wf-bench", "wf-mimic", "orca-map-mobile"]),
    ].into_iter().flatten().collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // When a file of the VM crate changes, Then its tests are planned, and the planner's, the `wf vm` crate's and wf's, which build it
    // When a file of the bucket crate changes, Then the crates that build it are planned with it
    // When a file of the ci crate, the planner, the `wf vm` crate or the ask crate changes, Then its tests are planned, and wf's, which builds it
    assert_eq!(planned("clis/pipeline/src/infrastructure/ci_comment.rs"), with(dependants("pipeline", &["deploy", "wf"]), &["pipeline changed"]));
    assert_eq!(planned("clis/pipeline/src/infrastructure/legs.rs"), with(dependants("pipeline", &["deploy", "wf"]), &["pipeline changed"]));
    assert_eq!(planned("clis/deploy/src/infrastructure/ship_eas.rs"), with(dependants("deploy", &["wf"]), &["deploy changed"]));
    assert_eq!(planned("clis/deploy/src/vm_ops.rs"), with(dependants("deploy", &["wf"]), &["deploy changed"]));
    assert_eq!(planned("clis/wf-login/src/infrastructure/vnc/engine.rs"), with(dependants("wf-login", &["wf"]), &["wf-login changed"]));
    assert_eq!(planned("clis/rca/src/infrastructure/dispatch.rs"), with(dependants("rca", &["wf-bench", "wf"]), &["rca changed"]));
    assert_eq!(planned("clis/harness-core/src/infrastructure/device/lua.rs"), with(dependants("wf-harness", &["wf-bench"]), &["wf-harness depends on harness-core (cargo)", "harness-flow depends on harness-core (cargo)", "wf depends on harness-flow (cargo)", "pipeline depends on harness-core (cargo)", "deploy depends on pipeline (cargo)"]));
    assert_eq!(planned("clis/wf-bench/src/infrastructure/bench.rs"), with(dependants("wf-bench", &["wf"]), &["wf-bench changed"]));
    // When a file of wf itself changes, Then only wf's tests are planned
    assert_eq!(planned("clis/wf/src/main.rs"), set(&["wf changed"]));
    // When a file of a crate wf runs as a separate binary changes, Then that crate's tests are planned: wf does not build it
    assert_eq!(planned("clis/t3-serve/src/infrastructure/verbs.rs"), set(&["t3-serve changed"]));
    // wf-mimic builds rca-exec (its GitHub Projects recording verb runs the hosted project actions), so a change there plans wf-mimic and the crates whose flow tests run it
    assert_eq!(planned("clis/rca-exec/src/infrastructure/verbs.rs"), set(&["rca-exec changed", "wf-mimic depends on rca-exec (cargo)", "orca-map-mobile its flow tests run wf-mimic"]));
    // When a file that shapes the Nx graph changes, Then the planner's tests, which hold the cache's contract, are planned, and the ship
    // crate's and wf's through their dependency: the Nx cache replays them, as the contract inputs are the planner's own
    assert_eq!(planned("tooling/nx/lua.ts"), set(&["pipeline the Nx graph or its inputs changed (the cache's contract suite)", "deploy depends on pipeline (cargo)", "wf depends on pipeline (cargo)"]));
    // When a file of a crate the remote chat agent's flow tests build or run changes, outside the service's own package, Then the service's flow
    // suite is planned: the executor binary it runs (a file no case above edited: an edit the checkout already holds is no change)
    let packages_of = |file: &str| -> Vec<String> { plan_of(file)["stages"]["flow-tests"].as_array().unwrap().iter().filter_map(|t| t["package"].as_str().map(str::to_string)).collect() };
    assert_eq!(packages_of("clis/rca-exec/src/domain/mod.rs"), ["@app/remote-chat-agent"]);
    // When a file of a wire contract or of the test kit, both released to the registry, changes with no release, Then the service that takes it by
    // version plans nothing
    for file in ["libraries/agent-api/agent-api-agent/src/domain/events.rs", "libraries/agent-api/exec-testkit/src/testing/cli.rs"] {
        assert_eq!(packages_of(file), Vec::<String>::new(), "{file}");
    }
}

const RCA_GROUPS: [&str; 2] = ["alpha", "beta"];

/// The rca crate declares two e2e groups, as a crate with a slow live-model suite does: this repository has none, so the copy is given one.
fn declare_rca_e2e_groups(w: &Workspace) {
    let manifest = w.path("clis/rca/Cargo.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let declared = "[package.metadata.e2e]\ngroups = [\"alpha\", \"beta\"]\nuses = [\"rca-service\"]\nshared = [\"tests/e2e/support.rs\", \"tests/flow/support/**\"]\nsrc = [\"src/lib.rs\", \"src/infrastructure/dispatch_run.rs\", \"src/infrastructure/rca_client.rs\"]\n\n";
    std::fs::write(&manifest, text.replace("[package.metadata.arch]", &format!("{declared}[package.metadata.arch]"))).unwrap();
    for (file, body) in [("e2e.rs", "mod alpha;\nmod beta;\n"), ("e2e/support.rs", "\n"), ("e2e/alpha.rs", "\n"), ("e2e/beta.rs", "\n")] {
        let path = w.path(&format!("clis/rca/tests/{file}"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
}

#[test]
fn a_crate_with_e2e_groups_plans_one_entry_per_group_for_a_change_of_its_own_and_none_for_one_of_a_dependency() {
    // Given this repository's files as a git checkout
    let w = Workspace::copy();
    declare_rca_e2e_groups(&w);
    let git = |args: &[&str]| crate::support::git_command().args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(w.dir.path()).output().unwrap();
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    assert!(git(&["commit", "-q", "-m", "The copy"]).status.success());
    // And the e2e entries of the rca crate a commit that changes `file` would plan, by group and Nx target
    let planned = |file: &str| -> BTreeSet<String> {
        let mut entries = BTreeSet::new();
        let base = String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout).trim().to_string();
        w.with_edit(file, || {
            assert!(git(&["add", file]).status.success());
            let sha = w.commit("Change one file");
            let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
            assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
            entries = last_line(&r)["stages"]["cli-e2e-tests"].as_array().unwrap().iter().filter(|t| t["crate"] == "rca").map(|t| format!("{} {}", t["group"].as_str().unwrap_or("-"), t["target"].as_str().unwrap_or("-"))).collect();
        });
        entries
    };

    // When a file of the crate changes, Then every group is an entry of its own, run as its own Nx task
    let every: BTreeSet<String> = RCA_GROUPS.iter().map(|g| format!("{g} cargo-e2e-{g}")).collect();
    assert_eq!(planned("clis/rca/src/infrastructure/worker_run.rs"), every);
    // When only a crate it builds on changes, Then no group is planned, only the suite without its groups (the smoke entry)
    assert_eq!(planned("clis/wf-kit/src/infrastructure/args.rs"), set(&["- cargo-e2e-smoke"]));
}

#[test]
fn nx_reruns_an_e2e_group_exactly_when_its_test_file_or_what_every_group_reads_changed() {
    let w = Workspace::copy();
    declare_rca_e2e_groups(&w);
    // the double logs the crate and the test filter each task was asked for
    write_script(&w.bin.join("cargo"), "if [ \"$1\" = metadata ]; then echo 'the Nx graph must not need cargo' >&2; exit 1; fi\nwhile [ $# -gt 0 ]; do [ \"$1\" = -p ] && p=\"$2\"; last=\"$1\"; shift; done\necho \"cargo $p $last\" >> \"$RAN_LOG\"\n");
    let entries: Vec<Value> = RCA_GROUPS.iter().map(|g| json!({ "kind": "e2e", "crate": "rca", "group": g, "target": format!("cargo-e2e-{g}") })).collect();
    let plan = w.plan("cli-e2e-tests", entries);
    let groups = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|g| format!("cargo rca {g}::")).collect() };
    let every = groups(&RCA_GROUPS);

    // Given every group passed once
    let (r, did) = w.run_stage("cli-e2e-tests", &plan, &[]);
    assert_eq!((r.exit_code, did), (0, every.clone()), "{}\n{}", r.stdout, r.stderr);
    // Then nothing changed means nothing runs
    assert_eq!(w.run_stage("cli-e2e-tests", &plan, &[]).1, ran(&[]));

    // When a file changes, Then exactly the groups that read it run again
    let cases: Vec<(&str, &str, BTreeSet<String>)> = vec![
        ("the test file of one group", "clis/rca/tests/e2e/alpha.rs", groups(&["alpha"])),
        ("the test file of another group", "clis/rca/tests/e2e/beta.rs", groups(&["beta"])),
        ("the helpers every group imports", "clis/rca/tests/e2e/support.rs", every.clone()),
        ("the module list of the suite", "clis/rca/tests/e2e.rs", every.clone()),
        ("the support the suite shares with the flow tests", "clis/rca/tests/flow/support/mod.rs", every.clone()),
        ("the source the asks go through", "clis/rca/src/infrastructure/dispatch_run.rs", every.clone()),
        ("the rca client every ask calls", "clis/rca/src/infrastructure/rca_client.rs", every.clone()),
        ("the worker, which no ask runs", "clis/rca/src/infrastructure/worker_run.rs", ran(&[])),
        ("a flow test of the crate", "clis/rca/tests/flow/ask.rs", ran(&[])),
        ("the lockfile", "clis/Cargo.lock", every.clone()),
        ("a crate it builds on", "clis/wf-kit/src/infrastructure/args.rs", every.clone()),
        ("a doc", "docs/plans/nx-cache/plan.md", ran(&[])),
    ];
    for (what, file, expected) in cases {
        w.with_edit(file, || assert_eq!(w.run_stage("cli-e2e-tests", &plan, &[]).1, expected, "{what}: {file}"));
    }
    // And once each file is back, everything is replayed again
    assert_eq!(w.run_stage("cli-e2e-tests", &plan, &[]).1, ran(&[]));
}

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

#[test]
fn fresh_package_stage_runs_again_every_task_the_cache_would_replay() {
    let w = Workspace::copy();
    let packages = package_plan(&w);
    let expected: BTreeSet<String> = HARNESS.iter().flat_map(|n| ["typecheck", "lint", "test:unit"].map(|s| format!("{n} {s}"))).collect();
    let stage = |extra: &[&str]| {
        let _ = std::fs::remove_file(&w.log);
        let mut args = vec!["test", "run", "--stage", "typecheck-lint-unit-tests", "--plan", packages.to_str().unwrap()];
        args.extend_from_slice(extra);
        let r = w.wf(&args, &[]);
        let did: BTreeSet<String> = std::fs::read_to_string(&w.log).unwrap_or_default().lines().map(str::to_string).collect();
        (r, did)
    };

    // Given every task of the stage passed once, and a second run with nothing changed replays them all
    let (r, did) = stage(&[]);
    assert_eq!((r.exit_code, did), (0, expected.clone()), "{}", r.stderr);
    assert_eq!(stage(&[]).1, ran(&[]));

    // When the stage runs with --fresh, Then the log shows every task ran again and the summary says so
    let (r, did) = stage(&["--fresh"]);
    assert_eq!((r.exit_code, did), (0, expected), "{}\n{}", r.stdout, r.stderr);
    let summary = last_line(&r);
    assert_eq!((summary["ok"].clone(), summary["fresh"].clone()), (json!(true), json!(true)), "{}", r.stdout);
    assert!(summary["kinds"].as_array().unwrap().iter().all(|k| k["verdict"] == "pass"));
}
