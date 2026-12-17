use crate::nx_cache::{flow_plan, ran, set, Workspace, ANDROID, BROWSER, CRATES, SERVICES};
use std::collections::BTreeSet;

/// The round-robin share `part` of `parts` of a table of cases.
pub(crate) fn share<T>(items: Vec<T>, part: usize, parts: usize) -> Vec<T> {
    items.into_iter().skip(part).step_by(parts).collect()
}

pub(crate) const FLOW_SHARES: usize = 4;

pub(crate) fn rerun_flow_cases(part: usize) {
    let w = Workspace::copy();
    let flows = flow_plan(&w);
    let pkg = |names: &[&str], scripts: &[&str]| -> BTreeSet<String> { names.iter().flat_map(|n| scripts.iter().map(move |s| format!("{n} {s}"))).collect() };
    let cargo = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| format!("cargo {n}")).collect() };
    let flow = |services: &[&str], crates: &[&str]| -> BTreeSet<String> { pkg(services, &["test:flow"]).union(&cargo(crates)).cloned().collect() };

    // Given all flow tasks passed, Then they replay without any edit
    let (r, did) = w.run_lane("flow", &flows, &[]);
    assert_eq!((r.exit_code, did), (0, flow(&SERVICES, &CRATES)), "{}", r.stderr);
    assert_eq!(w.run_lane("flow", &flows, &[]).1, ran(&[]));

    let flow_cases: Vec<(&str, &str, BTreeSet<String>)> = vec![
        ("the crate every service takes from the registry: no service flow test reruns", "backend/service-kit/src/infrastructure/heartbeat.rs", flow(&[], &[])),
        ("a crate the CLIs build, and the agent service reaches through its own dependencies", "clis/http/src/lib.rs", flow(&["@app/remote-chat-agent"], &["cli-http", "agent-config-sync", "cdp", "harness-flow", "knowledge", "wf", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "secrets", "deploy", "wf-tailnet"])),
        ("a library a CLI and a service take from the registry", "libraries/rca-core/src/file_store.rs", flow(&[], &["rca-core", "rca-ladder"])),
        ("one crate's flow test", "clis/cdp/tests/flow.rs", flow(&[], &["cdp"])),
        ("a wf crate with a flow test of its own", "clis/pipeline/src/infrastructure/ci_comment.rs", flow(&[], &["pipeline", "deploy", "wf"])),
        ("the bucket crate the publisher and the planner build on","clis/wf-bucket/src/infrastructure/cache_runs.rs", flow(&[], &["harness-flow", "wf-bucket", "wf-bench", "wf-harness", "pipeline", "deploy", "wf"])),
        ("the VM crate every caller of vm-ops-api builds", "clis/wf-tailnet/src/vm_exec.rs", flow(&[], &["harness-flow", "wf-tailnet", "rca", "wf-bench", "wf-harness", "wf-login", "pipeline", "deploy", "wf"])),
        ("the planner crate", "clis/pipeline/src/infrastructure/legs.rs", flow(&[], &["pipeline", "deploy", "wf"])),
        ("the crate of `wf ship` and `wf check --deployed`", "clis/deploy/src/infrastructure/ship_eas.rs", flow(&[], &["deploy", "wf"])),
        ("the crate of the `wf vm` verbs", "clis/deploy/src/vm_ops.rs", flow(&[], &["deploy", "wf"])),
        ("the crate of `wf secret login` and the desktop's listener", "clis/wf-login/src/infrastructure/vnc/engine.rs", flow(&[], &["wf-login", "deploy", "wf"])),
        ("the crate of `wf rca ask` and the worker", "clis/rca/src/infrastructure/dispatch.rs", flow(&[], &["rca", "wf-bench", "wf"])),
        ("the device harness crate", "clis/harness-core/src/infrastructure/device/lua.rs", flow(&[], &["harness-flow", "wf-harness", "wf-bench", "pipeline", "deploy", "wf"])),
        ("the crate of `wf bench`", "clis/wf-bench/src/infrastructure/bench.rs", flow(&[], &["wf-bench", "wf"])),
        ("the secrets crate every wf crate that reads a value builds", "clis/secrets/src/infrastructure/secrets/util.rs", flow(&[], &["agent-config-sync", "harness-flow", "knowledge", "secrets", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "deploy", "wf-tailnet", "wf"])),
        ("the kit every wf crate builds, and rca-exec, whose binary the agent service's flow tests run", "clis/wf-kit/src/infrastructure/args.rs", flow(&["@app/remote-chat-agent"], &["harness-flow", "knowledge", "agent-config-sync", "secrets", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "deploy", "wf-tailnet", "wf"])),
        ("a double the flow tests share (in src, so its users rerun)", "clis/wf-testkit/src/testing/stubs.rs", flow(&[], &["agent-config-sync", "harness-flow", "knowledge", "secrets", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "deploy", "wf-tailnet", "wf"])),
        ("the flow test of a crate inside a service", "backend/leetcode-backend/service/tests/flow.rs", flow(&["@app/leetcode-backend"], &[])),
        ("the CLIs' lockfile, which an edit that does not parse makes the whole file (the agent service's flow tests run rca-exec from it)", "clis/Cargo.lock", flow(&["@app/remote-chat-agent"], &CRATES.iter().copied().filter(|c| *c != "rca-core" && *c != "rca-ladder").collect::<Vec<_>>())),
        ("the libraries' lockfile, also read by the deployment fixture", "libraries/Cargo.lock", flow(&[], &["rca-core", "rca-ladder", "deploy"])),
        ("the service-kit workspace lockfile, read by deployment tests for excluded build inputs", "backend/Cargo.lock", flow(&[], &["deploy"])),
        ("a TypeScript library", "tooling/browser-harness/src/core/contracts.ts", ran(&[])),
        ("an Nx plugin (pipeline's flow tests hold this contract, its dependants' hashes do not)", "tooling/nx/lua.ts", flow(&[], &["pipeline"])),
        ("a doc", "docs/plans/nx-cache/plan.md", ran(&[])),
    ];
    let mut wrong = Vec::new();
    for (what, file, expected) in share(flow_cases, part, FLOW_SHARES) {
        w.with_edit(file, || {
            let got = w.run_lane("flow", &flows, &[]).1;
            if got != expected {
                wrong.push(format!("{what}: {file}\n  got      {got:?}\n  expected {expected:?}"));
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // When only a comment of the CLIs' lockfile changes, Then only the deployment flows that read the fixture directly rerun
    if part == 0 {
        let header = std::fs::read_to_string(w.path("clis/Cargo.lock")).unwrap().lines().next().unwrap().to_string();
        w.with_replace("clis/Cargo.lock", &header, &format!("{header} (a comment)"), || assert_eq!(w.run_lane("flow", &flows, &[]).1, flow(&[], &["deploy"]), "a comment in clis/Cargo.lock"));
    }
    // And once each file is back, everything is replayed again
    assert_eq!(w.run_lane("flow", &flows, &[]).1, ran(&[]));
}

pub(crate) fn warm_e2e_harnesses() -> Workspace {
    let w = Workspace::copy();

    // Given every focused test passed once on each harness
    for platform in ["browser", "android"] {
        let plan = w.e2e_plan(platform);
        let (r, did) = w.run_lane(platform, &plan, &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        let all: &[&str] = if platform == "browser" { &BROWSER } else { &ANDROID };
        assert_eq!(did, all.iter().map(|t| format!("e2e {platform} {t}")).collect(), "the first run runs every test");
    }
    // Then nothing changed means nothing runs
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])));
    w
}

pub(crate) struct E2eEdit {
    pub scenario: &'static str,
    pub path: &'static str,
    pub browser: &'static [&'static str],
    pub android: &'static [&'static str],
}

pub(crate) fn check_e2e_edits(edits: &[E2eEdit]) {
    // Given both harnesses have cached results
    let w = warm_e2e_harnesses();
    for edit in edits {
        // When one file changes, Then exactly the tests that read it run on each harness
        w.with_edit(edit.path, || {
            assert_eq!(
                (w.would_run("browser"), w.would_run("android")),
                (set(edit.browser), set(edit.android)),
                "{}: {}", edit.scenario, edit.path,
            );
        });
    }
}
