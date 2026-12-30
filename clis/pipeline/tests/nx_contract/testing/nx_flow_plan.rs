use crate::nx_cache::{last_line, set, Workspace};
use crate::support::repo_root;
use serde_json::Value;
use std::{collections::BTreeSet, path::Path, process::Command};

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
    // no background repack: it removed loose objects under the next commit on a loaded machine
    let git = |args: &[&str]| crate::support::git_command().args(["-c", "maintenance.auto=false", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(w.dir.path()).output().unwrap();
    let write = |args: &[&str]| {
        let result = git(args);
        assert!(result.status.success(), "{args:?}: {}", String::from_utf8_lossy(&result.stderr));
        String::from_utf8(result.stdout).unwrap().trim().to_string()
    };
    write(&["init", "-q"]);
    write(&["add", "-A"]);
    write(&["commit", "-q", "-m", "The copy"]);
    let graph = Command::new(w.path("node_modules/.bin/nx"))
        .args(["graph", "--print"])
        .current_dir(w.dir.path())
        .env("NX_DAEMON", "false")
        .env("NX_ISOLATE_PLUGINS", "false")
        .output()
        .unwrap();
    assert!(graph.status.success(), "{}", String::from_utf8_lossy(&graph.stderr));
    let graph_path = w.aside.path().join("graph.json");
    std::fs::write(&graph_path, graph.stdout).unwrap();
    let graph_path = graph_path.to_str().unwrap();
    // And the crate flow tests a commit that changes `file` would plan, by crate and reason
    let plan_of = |file: &str| -> Value {
        let head = || write(&["rev-parse", "HEAD"]);
        let (base, mut planned) = (head(), Value::Null);
        assert!(w.path(file).is_file(), "missing planner input: {file}");
        w.with_edit(file, || {
            write(&["add", file]);
            write(&["commit", "-q", "-m", &format!("Change {file}")]);
            let sha = head();
            let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[("WF_NX_GRAPH_FILE", graph_path)]);
            assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
            planned = last_line(&r);
        });
        planned
    };
    let planned = |file: &str| -> BTreeSet<String> { plan_of(file)["tasks"].as_array().unwrap().iter().filter(|task| matches!(task["kind"].as_str(), Some("flow" | "contract"))).filter_map(|t| Some(format!("{} {}", t["crate"].as_str()?, t["why"][0].as_str()?))).collect() };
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
        by_crate("clis/secrets/src/infrastructure/secrets/util.rs", &["secrets", "agent-config-sync", "rca", "wf-bucket", "wf-lib", "wf-login", "wf-run", "deploy", "wf-tailnet", "wf", "pipeline", "wf-harness", "harness-flow", "wf-bench", "wf-mimic", "orca-map-mobile"]),
        by_crate("clis/wf-tailnet/src/infrastructure/tailnet.rs", &["wf-tailnet", "rca", "wf-bench", "wf-harness", "wf-login", "pipeline", "deploy", "wf", "harness-flow"]),
        by_crate("clis/wf-bucket/src/infrastructure/cache_runs.rs", &["wf-bucket", "wf-run", "pipeline", "deploy", "wf", "wf-harness", "harness-flow", "wf-bench", "wf-mimic", "orca-map-mobile"]),
    ].into_iter().flatten().collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // When a file of the VM crate changes, Then its tests are planned, and the planner's, the `wf vm` crate's and wf's, which build it
    // When a file of the bucket crate changes, Then the crates that build it are planned with it
    // When a file of the ci crate, the planner, the `wf vm` crate or the ask crate changes, Then its tests are planned, and wf's, which builds it
    assert_eq!(planned("clis/pipeline/src/infrastructure/ci_comment.rs"), with(dependants("pipeline", &["deploy", "wf"]), &["pipeline changed"]));
    assert_eq!(planned("clis/pipeline/src/infrastructure/legs.rs"), with(dependants("pipeline", &["deploy", "wf"]), &["pipeline changed"]));
    // When only a test file of a crate changes, Then no dependent crate is planned: tests are not compiled into dependents
    assert_eq!(planned("clis/pipeline/tests/nx_contract_support/nx_cache.rs"), set(&["pipeline changed"]));
    // and no e2e runbook: a CLI's tests are not an input of the app they drive
    let e2e_planned = plan_of("clis/pipeline/tests/nx_contract_support/cli_e2e_fixture.rs")["tasks"].as_array().unwrap().iter().filter(|task| task["kind"] == "e2e" && task.get("crate").is_none()).count();
    assert_eq!(e2e_planned, 0);
    assert_eq!(planned("clis/deploy/src/infrastructure/ship_eas.rs"), with(dependants("deploy", &["wf"]), &["deploy changed"]));
    assert_eq!(planned("clis/deploy/src/infrastructure/vm_logs.rs"), with(dependants("deploy", &["wf"]), &["deploy changed"]));
    assert_eq!(planned("clis/wf-login/src/infrastructure/vnc/engine.rs"), with(dependants("wf-login", &["wf"]), &["wf-login changed", "deploy a flow input changed: clis/wf-login/src/infrastructure/vnc/engine.rs"]));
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
    let packages_of = |file: &str| -> Vec<String> {
        plan_of(file)["tasks"].as_array().unwrap().iter()
            .filter(|task| task.get("crate").is_none() && matches!(task["kind"].as_str(), Some("flow" | "contract")))
            .filter_map(|task| task["package"].as_str().map(str::to_string)).collect()
    };
    assert_eq!(packages_of("clis/rca-exec/src/domain/mod.rs"), ["@app/remote-chat-agent"]);
    // When a file of a wire contract or of the test kit, both released to the registry, changes with no release, Then the service that takes it by
    // version plans nothing
    for file in ["libraries/agent-api/agent-api-agent/src/domain/events.rs", "libraries/agent-api/exec-testkit/src/testing/cli.rs"] {
        assert_eq!(packages_of(file), Vec::<String>::new(), "{file}");
    }
}
