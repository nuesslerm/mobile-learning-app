use crate::nx_cache::{flow_plan, package_plan, ran, set, Workspace, ANDROID, BROWSER, CRATES, HARNESS, SERVICES};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The round-robin share `part` of `parts` of a table of cases.
pub(crate) fn share<T>(items: Vec<T>, part: usize, parts: usize) -> Vec<T> {
    items.into_iter().skip(part).step_by(parts).collect()
}

#[test]
fn given_a_table_cut_into_shares_when_every_share_is_taken_then_each_case_is_in_exactly_one() {
    let table: Vec<usize> = (0..10).collect();
    let mut seen: Vec<usize> = (0..3).flat_map(|p| share(table.clone(), p, 3)).collect();
    seen.sort();
    assert_eq!(seen, table);
}

/// One share of the cases (`nx_rerun_<n>`): the table of edits is cut round-robin so no one test runs the minutes the whole table takes. Share 0 also checks the typecheck cases and the lockfile comment.
pub(crate) fn rerun_cases(part: usize, parts: usize) {
    let w = Workspace::copy();
    let (packages, flows) = (package_plan(&w), flow_plan(&w));
    let pkg = |names: &[&str], scripts: &[&str]| -> BTreeSet<String> { names.iter().flat_map(|n| scripts.iter().map(move |s| format!("{n} {s}"))).collect() };
    let cargo = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| format!("cargo {n}")).collect() };
    let flow = |services: &[&str], crates: &[&str]| -> BTreeSet<String> { pkg(services, &["test:flow"]).union(&cargo(crates)).cloned().collect() };

    // Given every task passed once
    let (r, did) = w.run_stage("typecheck-lint-unit-tests", &packages, &[]);
    assert_eq!((r.exit_code, did), (0, pkg(&HARNESS, &["typecheck", "lint", "test:unit"])), "{}", r.stderr);
    let (r, did) = w.run_stage("flow-tests", &flows, &[]);
    assert_eq!((r.exit_code, did), (0, flow(&SERVICES, &CRATES)), "{}", r.stderr);
    // Then nothing changed means nothing runs
    assert_eq!(w.run_stage("typecheck-lint-unit-tests", &packages, &[]).1, ran(&[]));
    assert_eq!(w.run_stage("flow-tests", &flows, &[]).1, ran(&[]));

    let typecheck_cases: Vec<(&str, &str, BTreeSet<String>)> = vec![
        ("a library everything depends on", "tooling/browser-harness/src/core/contracts.ts", pkg(&HARNESS, &["typecheck", "test:unit"]).union(&pkg(&["@tooling/browser-harness"], &["lint"])).cloned().collect()),
        ("the browser shell frame UI, whose page the browser-harness tool builds from it", "clis/harness-browser/plugins/device-frame-ui/src/adapters/App.tsx", pkg(&["@tooling/device-frame-ui"], &["typecheck", "lint", "test:unit"]).union(&pkg(&["@tooling/browser-harness"], &["typecheck", "test:unit"])).cloned().collect()),
        ("a library's own test", "tooling/browser-harness/src/core/added.test.ts", pkg(&["@tooling/browser-harness"], &["typecheck", "lint", "test:unit"])),
        ("an unrelated library", "frontend/libraries/gesture-geometry/src/index.ts", ran(&[])),
        ("a doc", "docs/plans/nx-cache/plan.md", ran(&[])),
    ];
    for (what, file, expected) in typecheck_cases.into_iter().filter(|_| part == 0) {
        w.with_edit(file, || assert_eq!(w.run_stage("typecheck-lint-unit-tests", &packages, &[]).1, expected, "{what}: {file}"));
    }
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
        ("the libraries' lockfile", "libraries/Cargo.lock", flow(&[], &["rca-core", "rca-ladder"])),
        ("the lockfile of the service-kit workspace: no service builds from it", "backend/Cargo.lock", flow(&[], &[])),
        ("a TypeScript library", "tooling/browser-harness/src/core/contracts.ts", ran(&[])),
        ("an Nx plugin (pipeline's flow tests hold this contract, its dependants' hashes do not)", "tooling/nx/lua.ts", flow(&[], &["pipeline"])),
        ("a doc", "docs/plans/nx-cache/plan.md", ran(&[])),
    ];
    let mut wrong = Vec::new();
    for (what, file, expected) in share(flow_cases, part, parts) {
        w.with_edit(file, || {
            let got = w.run_stage("flow-tests", &flows, &[]).1;
            if got != expected {
                wrong.push(format!("{what}: {file}\n  got      {got:?}\n  expected {expected:?}"));
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // When only a comment of the CLIs' lockfile changes, Then no crate reruns: each hashes its own slice, none the whole file
    if part == 0 {
    let header = std::fs::read_to_string(w.path("clis/Cargo.lock")).unwrap().lines().next().unwrap().to_string();
    w.with_replace("clis/Cargo.lock", &header, &format!("{header} (a comment)"), || assert_eq!(w.run_stage("flow-tests", &flows, &[]).1, flow(&[], &[]), "a comment in clis/Cargo.lock"));
    }
    // And once each file is back, everything is replayed again
    assert_eq!(w.run_stage("typecheck-lint-unit-tests", &packages, &[]).1, ran(&[]));
    assert_eq!(w.run_stage("flow-tests", &flows, &[]).1, ran(&[]));
}


/// The e2e cases (`nx_e2e_<n>`): a share of the table of edits (`cases`, round-robin `(part, parts)`) and the runs after it (`tail`), so no one test runs both.
pub(crate) fn e2e_cases(cases: Option<(usize, usize)>, tail: bool) {
    let w = Workspace::copy();

    // Given every focused test passed once on each harness
    for platform in ["browser", "android"] {
        let plan = w.e2e_plan(platform);
        let (r, did) = w.run_stage(&format!("{platform}-e2e-tests"), &plan, &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        let all: &[&str] = if platform == "browser" { &BROWSER } else { &ANDROID };
        assert_eq!(did, all.iter().map(|t| format!("e2e {platform} {t}")).collect(), "the first run runs every test");
    }
    // Then nothing changed means nothing runs
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])));

    let (all_b, all_a) = (set(&BROWSER), set(&ANDROID));
    let table: Vec<(&str, &str, BTreeSet<String>, BTreeSet<String>)> = vec![
        ("an in-app feature's outer ring (ui)", "frontend/mla-tamagui/features/tamil-writing/ui/TamilCourseScreen.tsx", set(&["app-routes", "tamil-writing"]), set(&["tamil-native"])),
        ("an in-app feature's inner ring (data): unit tests cover it, e2e does not rerun", "frontend/mla-tamagui/features/tamil-writing/data/tamilCourse.ts", set(&[]), set(&[])),
        ("the leetcode feature's code", "frontend/mla-tamagui/features/leetcode/auth/LeetCodeBridge.tsx", set(&["app-routes", "editor-typing", "voice-edit"]), set(&[])),
        ("a new file in a feature's outer ring", "frontend/mla-tamagui/features/tamil-writing/ui/Added.tsx", set(&["app-routes", "tamil-writing"]), set(&["tamil-native"])),
        ("a feature package's code", "frontend/mla-tamagui/features/coding-agent/src/contracts/dispatchRuns.ts", set(&["app-routes", "voice-edit"]), set(&[])),
        // the whole-app test is app-routes in the browser; no focused Android test is, so an app change none of them names publishes an update
        // no Android run loads (progress ledger, 22 Oct S3 stage 1: open items)
        ("a feature package no test names", "frontend/mla-tamagui/features/shell/src/index.ts", set(&["app-routes"]), set(&[])),
        ("one test case's script", "e2e/editor-typing.lua", set(&["editor-typing"]), set(&[])),
        ("the Android warm-up every Android test starts with", "e2e/warm-app.lua", set(&[]), all_a.clone()),
        ("an Android golden", "docs/runbooks/goldens/android/editor-two-sum-result.json", set(&[]), all_a.clone()),
        ("a browser golden", "docs/runbooks/goldens/browser/web-home.json", all_b.clone(), set(&[])),
        ("the app shell", "frontend/mla-tamagui/app/_layout.tsx", all_b.clone(), all_a.clone()),
        ("a library every feature imports", "frontend/libraries/tamagui-design-system/src/organisms/collapsing-header.tsx", all_b.clone(), all_a.clone()),
        ("a library the app tooling imports outside the features", "libraries/browser-client/src/index.mjs", set(&["app-routes"]), set(&[])),
        // a service has its own deployment verification tests (owner, 18 Oct), and the lockfile counts only through the packages the code imports
        ("the backend a test calls", "backend/remote-chat-agent/service/src/api/app.rs", set(&[]), set(&[])),
        ("a crate that backend builds", "libraries/rca-core/src/file_store.rs", set(&[]), set(&[])),
        ("the lockfile, no package changed", "pnpm-lock.yaml", set(&[]), set(&[])),
        ("a patch file alone (pnpm records its hash in the lockfile)", "patches/sonner-native@0.26.4.patch", set(&[]), set(&[])),
        ("the rest of wf (owner, 18 Oct)", "clis/wf/src/main.rs", set(&[]), set(&[])),
        // the device harness reruns the tests it drives (A5, 20 Oct): each platform's driver its own, the shared Lua API both
        ("the Android driver", "clis/harness-android/src/infrastructure/driver.rs", set(&[]), all_a.clone()),
        ("the browser driver", "clis/harness-browser/src/infrastructure/browser_launch.rs", all_b.clone(), set(&[])),
        ("the Lua API both drivers serve", "clis/harness-core/src/infrastructure/device/lua.rs", all_b.clone(), all_a.clone()),
        ("the command dispatcher both drivers serve", "clis/harness-core/src/infrastructure/device/commands.rs", all_b.clone(), all_a.clone()),
        ("the browser's page finder", "clis/harness-browser/src/infrastructure/browser_find.js", all_b.clone(), set(&[])),
        ("the server of the web export the browser tests load", "clis/pipeline/src/infrastructure/export_site.rs", all_b.clone(), set(&[])),
        ("the HTTP listener that server answers through", "clis/harness-core/src/infrastructure/staticd.rs", all_b.clone(), set(&[])),
        // the stage runner only starts browser units and hands each its base; a native unit also gets the update it loads from it
        ("the runner that picks each unit's target", "clis/pipeline/src/infrastructure/e2e_run.rs", set(&[]), all_a.clone()),
        ("the resolver of the update an Android unit loads", "clis/pipeline/src/infrastructure/device_run.rs", set(&[]), all_a.clone()),
        ("the CDP crate the browser driver runs on", "clis/cdp/src/infrastructure/attached.rs", all_b.clone(), set(&[])),
        ("a feature's unit test", "frontend/mla-tamagui/features/leetcode/auth/__tests__/webBridgeClient.test.ts", set(&[]), set(&[])),
        ("a doc", "docs/plans/nx-cache/plan.md", set(&[]), set(&[])),
        ("a service no test calls", "backend/leetcode-backend/service/src/main.rs", set(&[]), set(&[])),
    ];
    for (what, file, browser, android) in share(table, cases.map_or(0, |c| c.0), cases.map_or(1, |c| c.1)).into_iter().filter(|_| cases.is_some()) {
        // When one file changes, Then exactly the tests that read it run, on each harness
        w.with_edit(file, || assert_eq!((w.would_run("browser"), w.would_run("android")), (browser, android), "{what}: {file}"));
    }
    if !tail {
        return;
    }
    // When a package the leetcode feature imports is patched anew (its patch hash in the lockfile), Then the tests that drive
    // leetcode run, and Tamil's, which never loads it, stays replayed
    let sonner = std::fs::read_to_string(w.path("pnpm-lock.yaml")).unwrap().lines().find(|l| l.starts_with("  sonner-native@")).unwrap().to_string();
    let repatched = format!("{}0", &sonner[..sonner.len() - 1]);
    w.with_replace("pnpm-lock.yaml", &sonner, &repatched, || {
        assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&["app-routes", "editor-typing", "voice-edit"]), set(&[])), "sonner-native patched");
    });
    // And once each file is back, every test is replayed again
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])), "every edit put back");

    // Given a test fails after its feature changed, When it is run again unchanged, Then it runs again: a failure is never replayed
    w.with_edit("frontend/mla-tamagui/features/tamil-writing/ui/TamilCourseScreen.tsx", || {
        let plan = w.e2e_plan("android");
        let (r, did) = w.run_stage("android-e2e-tests", &plan, &[("FAIL_TEST", "tamil-native")]);
        assert_eq!((r.exit_code, did), (1, set(&["e2e android tamil-native"])), "{}", r.stdout);
        assert_eq!(w.would_run("android"), set(&["tamil-native"]), "the failure is not cached");
        let (r, did) = w.run_stage("android-e2e-tests", &plan, &[]);
        assert_eq!((r.exit_code, did), (0, set(&["e2e android tamil-native"])));
        let summary: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
        assert_eq!((summary["ran"].clone(), summary["cached"].as_array().unwrap().len()), (json!(["tamil-native"]), ANDROID.len() - 1), "the others are replayed with their earlier runs");
        assert_eq!(w.would_run("android"), set(&[]), "the pass is cached");
    });

    // Given run flags (an --update-goldens run), Then every test runs, cache or not
    let plan = w.e2e_plan("browser");
    let r = w.wf(&["test", "run", "--stage", "browser-e2e-tests", "--plan", plan.to_str().unwrap(), "--sha", "seeded", "--out", w.aside.path().join("flags").to_str().unwrap(), "--", "--update-goldens"], &[]);
    let summary: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
    assert_eq!(summary["ran"].as_array().unwrap().len(), 4, "{}", r.stdout);
}
