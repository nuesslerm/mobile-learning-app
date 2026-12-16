//! The Nx cache's contract (owner, 18 Oct): a task runs again exactly when one of its inputs changed, and is replayed exactly
//! when none did. The workspace is a copy of this repository's files with its real `nx.json`, the plugins in `tooling/nx` and
//! the real Nx; only the work is doubled: the `wf` an e2e target calls, the package scripts and `cargo test` write the task
//! they ran to a log (a replay prints the same output, so the log, not the output, says what ran). Each case edits one file,
//! runs the stage through `wf test run --stage`, compares what ran with what must, and puts the file back.
use crate::support::{repo_root, run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const BROWSER: [&str; 4] = ["app-routes", "editor-typing", "tamil-writing", "voice-edit"];
const ANDROID: [&str; 1] = ["tamil-native"];
const HARNESS: [&str; 2] = ["@tooling/browser-harness", "@tooling/device-frame-ui"];
const SERVICES: [&str; 4] = ["@app/leetcode-auth-cookie-capture", "@app/leetcode-backend", "@app/remote-chat-agent", "@backend/reporting-service"];
const CRATES: [&str; 17] = ["agent-config-sync", "cdp", "cli-http", "harness-flow", "knowledge", "rca-core", "rca-ladder", "wf", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "secrets", "deploy", "wf-tailnet"];

pub(crate) struct Workspace {
    dir: tempfile::TempDir,
    /// The doubles, plans, logs and run dirs: outside the workspace, so they are no project's files.
    pub(crate) aside: tempfile::TempDir,
    bin: PathBuf,
    log: PathBuf,
}

pub(crate) fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

pub(crate) fn write_script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(path, perms).unwrap();
}

impl Workspace {
    /// The repository's tracked and new files (not the ignored ones), its installed node_modules, and the doubles.
    pub(crate) fn copy() -> Workspace {
        let repo = repo_root();
        let dir = tempfile::Builder::new().prefix("wf-flow-nx-").tempdir().unwrap();
        let listed = crate::support::git_command().args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).current_dir(&repo).output().unwrap();
        for file in String::from_utf8_lossy(&listed.stdout).split('\0').filter(|f| !f.is_empty() && !f.starts_with("references/")) {
            let (from, to) = (repo.join(file), dir.path().join(file));
            if from.is_file() {
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(&from, &to).unwrap();
            }
        }
        std::os::unix::fs::symlink(repo.join("node_modules"), dir.path().join("node_modules")).unwrap();
        // each package's own links as pnpm wrote them (relative): Nx resolves a bare import (`@lib/...`) through them to the
        // copy's own library, and an npm package through the root node_modules to the store
        for manifest in String::from_utf8_lossy(&listed.stdout).split('\0').filter(|f| f.ends_with("/package.json") && !f.starts_with("references/")) {
            let modules = Path::new(manifest).parent().unwrap().join("node_modules");
            for entry in std::fs::read_dir(repo.join(&modules)).into_iter().flatten().flatten() {
                let scoped = entry.file_name().to_string_lossy().starts_with('@') && entry.path().is_dir() && !entry.path().is_symlink();
                let links: Vec<PathBuf> = if scoped { std::fs::read_dir(entry.path()).unwrap().flatten().map(|e| e.path()).collect() } else { vec![entry.path()] };
                for link in links.into_iter().filter(|l| l.is_symlink()) {
                    let to = dir.path().join(link.strip_prefix(&repo).unwrap());
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    std::os::unix::fs::symlink(std::fs::read_link(&link).unwrap(), to).unwrap();
                }
            }
        }
        let aside = tempfile::Builder::new().prefix("wf-flow-nx-aside-").tempdir().unwrap();
        let (bin, log) = (aside.path().join("bin"), aside.path().join("ran.log"));
        std::fs::create_dir_all(&bin).unwrap();
        // the e2e target's `wf test run <test> --platform <p> --sha <s> --out <dir>`: a pass, or a failure for $FAIL_TEST
        write_script(
            &bin.join("wf"),
            r#"test="$3"; while [ $# -gt 0 ]; do case "$1" in --platform) p="$2";; --out) out="$2";; esac; shift; done
echo "e2e $p $test" >> "$RAN_LOG"; mkdir -p "$out"
if [ "$FAIL_TEST" = "$test" ]; then echo '{"ok":false,"units":[]}' > "$out/summary.json"; exit 1; fi
echo "{\"ok\":true,\"sha\":\"seeded\",\"units\":[{\"test\":\"$test\",\"verdict\":\"pass\"}]}" > "$out/summary.json"
"#,
        );
        // the graph is built in CI jobs that have no Rust toolchain, so it must not need cargo (18 Oct: every e2e job failed)
        write_script(&bin.join("cargo"), "if [ \"$1\" = metadata ]; then echo 'the Nx graph must not need cargo' >&2; exit 1; fi\nwhile [ $# -gt 0 ]; do [ \"$1\" = -p ] && echo \"cargo $2\" >> \"$RAN_LOG\"; shift; done\n");
        let w = Workspace { dir, aside, bin, log };
        // each package script the stages run only says it ran
        for (name, root) in w.roots(&[&HARNESS[..], &SERVICES[..]].concat()) {
            let manifest = w.dir.path().join(&root).join("package.json");
            let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
            for script in ["typecheck", "lint", "test:unit", "test:flow"] {
                // the original stays as a comment: a `cargo -p <crate>` in it is what links the package to that crate
                let original = m["scripts"][script].as_str().unwrap_or_default().to_string();
                m["scripts"][script] = json!(format!("echo '{name} {script}' >> \"$RAN_LOG\" # {original}"));
            }
            std::fs::write(&manifest, serde_json::to_string_pretty(&m).unwrap()).unwrap();
        }
        w
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    /// Project name to root, from the real graph.
    fn roots(&self, names: &[&str]) -> Vec<(String, String)> {
        names
            .iter()
            .map(|n| {
                let out = Command::new(self.path("node_modules/.bin/nx")).args(["show", "project", n, "--json"]).current_dir(self.dir.path()).env("NX_DAEMON", "false").output().unwrap();
                let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("no project {n}: {}", String::from_utf8_lossy(&out.stderr)));
                (n.to_string(), v["root"].as_str().unwrap().to_string())
            })
            .collect()
    }

    pub(crate) fn wf(&self, args: &[&str], env: &[(&str, &str)]) -> RunResult {
        let mut opts = RunOpts::default().bin_dir(&self.bin).cwd(self.dir.path()).timeout(Duration::from_secs(300)).env("WF_TEST_REPO", &self.dir.path().display().to_string()).env("RAN_LOG", &self.log.display().to_string()).env("NX_DAEMON", "false").env("WF_NX_WHY", "0")
            // the copy shares the installed node_modules, so pnpm's check before `run` would reinstall it
            .env("pnpm_config_verify_deps_before_run", "false")
            .env("WF_E2E_BIN", &self.bin.join("wf").display().to_string());
        for (k, v) in env {
            opts = opts.env(k, v);
        }
        run_wf(args, &opts)
    }

    fn plan(&self, stage: &str, tests: Vec<Value>) -> PathBuf {
        let file = self.aside.path().join(format!("{stage}.json"));
        std::fs::write(&file, json!({ "stages": { stage: tests } }).to_string()).unwrap();
        file
    }

    fn e2e_plan(&self, platform: &str) -> PathBuf {
        let names: &[&str] = if platform == "browser" { &BROWSER } else { &ANDROID };
        self.plan(&format!("{platform}-e2e-tests"), names.iter().map(|n| json!({ "kind": "e2e", "name": n })).collect())
    }

    /// The e2e tests the stage would run now (`--probe`: Nx's verdict, nothing runs), at the commit the stages ran at.
    fn would_run(&self, platform: &str) -> BTreeSet<String> {
        self.would_run_at(platform, "seeded")
    }

    /// The same at `sha`: a native test is keyed by the commit whose update it loads, and a trailer is read from that commit.
    fn would_run_at(&self, platform: &str, sha: &str) -> BTreeSet<String> {
        let plan = self.e2e_plan(platform);
        let r = self.wf(&["test", "run", "--stage", &format!("{platform}-e2e-tests"), "--plan", plan.to_str().unwrap(), "--sha", sha, "--probe"], &[]);
        assert_eq!(r.exit_code, 0, "probe {platform}: {}\n{}", r.stdout, r.stderr);
        let v: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
        v["ran"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect()
    }

    /// Runs a stage for real (the work doubled) and returns what ran, from the log.
    fn run_stage(&self, stage: &str, plan: &Path, env: &[(&str, &str)]) -> (RunResult, BTreeSet<String>) {
        self.run_stage_at(stage, plan, "seeded", env)
    }

    fn run_stage_at(&self, stage: &str, plan: &Path, sha: &str, env: &[(&str, &str)]) -> (RunResult, BTreeSet<String>) {
        let _ = std::fs::remove_file(&self.log);
        let out = self.aside.path().join(format!("out-{stage}"));
        let r = self.wf(&["test", "run", "--stage", stage, "--plan", plan.to_str().unwrap(), "--sha", sha, "--out", out.to_str().unwrap()], env);
        let ran = std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect();
        (r, ran)
    }

    /// Commits nothing with `message` at the copy's head (the first call makes the copy a git repository) and returns the sha.
    fn commit(&self, message: &str) -> String {
        let git = |args: &[&str]| crate::support::git_command().args(args).current_dir(self.dir.path()).output().unwrap();
        if !self.path(".git").exists() {
            git(&["init", "-q"]);
        }
        let done = git(&["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", message]);
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout).trim().to_string()
    }

    /// Replaces one text in a file, runs `check`, and puts the file back.
    fn with_replace(&self, rel: &str, from: &str, to: &str, check: impl FnOnce()) {
        let file = self.path(rel);
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(before.contains(from), "{rel} has no {from}");
        std::fs::write(&file, before.replacen(from, to, 1)).unwrap();
        check();
        std::fs::write(&file, before).unwrap();
    }

    /// Edits one file (appends, or creates it), runs `check`, and puts the file back.
    pub(crate) fn with_edit(&self, rel: &str, check: impl FnOnce()) {
        let file = self.path(rel);
        let before = std::fs::read(&file).ok();
        let mut after = before.clone().unwrap_or_default();
        after.extend_from_slice(if rel.ends_with(".lua") { b"\n-- nx trigger case\n" } else if rel.ends_with(".md") || rel.ends_with(".yaml") { b"\n" } else { b"\n// nx trigger case\n" });
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, after).unwrap();
        check();
        match before {
            Some(b) => std::fs::write(&file, b).unwrap(),
            None => std::fs::remove_file(&file).unwrap(),
        }
    }
}

fn package_plan(w: &Workspace) -> PathBuf {
    let mut tests = Vec::new();
    for kind in ["typecheck", "lint", "unit"] {
        tests.extend(HARNESS.iter().map(|p| json!({ "kind": kind, "package": p })));
    }
    w.plan("typecheck-lint-unit-tests", tests)
}

fn flow_plan(w: &Workspace) -> PathBuf {
    let mut tests: Vec<Value> = SERVICES.iter().map(|p| json!({ "kind": "flow", "package": p })).collect();
    tests.extend(CRATES.iter().map(|c| json!({ "kind": "flow", "crate": c })));
    w.plan("flow-tests", tests)
}

pub(crate) fn ran(lines: &[String]) -> BTreeSet<String> {
    lines.iter().cloned().collect()
}

#[test]
fn nx_runs_an_e2e_test_exactly_when_its_feature_code_test_case_or_the_app_shell_changed_and_replays_it_otherwise() {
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
    let cases: Vec<(&str, &str, BTreeSet<String>, BTreeSet<String>)> = vec![
        ("an in-app feature's code", "frontend/mla-tamagui/features/tamil-writing/data/tamilCourse.ts", set(&["app-routes", "tamil-writing"]), set(&["tamil-native"])),
        ("the leetcode feature's code", "frontend/mla-tamagui/features/leetcode/auth/LeetCodeBridge.tsx", set(&["app-routes", "editor-typing", "voice-edit"]), set(&[])),
        ("a new file in a feature", "frontend/mla-tamagui/features/tamil-writing/data/added.ts", set(&["app-routes", "tamil-writing"]), set(&["tamil-native"])),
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
    for (what, file, browser, android) in cases {
        // When one file changes, Then exactly the tests that read it run, on each harness
        w.with_edit(file, || assert_eq!((w.would_run("browser"), w.would_run("android")), (browser, android), "{what}: {file}"));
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
    w.with_edit("frontend/mla-tamagui/features/tamil-writing/data/tamilCourse.ts", || {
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

#[test]
fn an_e2e_fresh_trailer_runs_the_stage_fresh() {
    let w = Workspace::copy();
    // Given a copy that is a git repository from the start (Nx honours .gitignore only inside one, so the hashes move with it)
    w.commit("The copy");
    // And every focused test passed once on each harness, so nothing would run
    for platform in ["browser", "android"] {
        let (r, _) = w.run_stage(&format!("{platform}-e2e-tests"), &w.e2e_plan(platform), &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
    }
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])));
    // And when the browser job builds the web export into the app's dist before its tests (git ignores it), nothing would run: a
    // built export is a product of the inputs the tests are keyed on, not one of them
    w.with_edit("frontend/mla-tamagui/dist/index.html", || assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])), "a built export is no input"));
    w.with_edit("frontend/mla-tamagui/dist/wf-export.json", || assert_eq!(w.would_run("browser"), set(&[]), "its stamp is no input"));

    // When the head commit carries `E2E-Fresh: android` and changes nothing
    let sha = w.commit("Measure the Android units again\n\nE2E-Fresh: android");
    // Then the Android probe names every test, and the browser stage stays replayed: the trailer names one platform
    assert_eq!((w.would_run("browser"), w.would_run_at("android", &sha)), (set(&[]), set(&ANDROID)));
    // When the Android stage runs at that commit, Then every test ran though its inputs are unchanged, and the summary says why
    let (r, did) = w.run_stage_at("android-e2e-tests", &w.e2e_plan("android"), &sha, &[]);
    assert_eq!((r.exit_code, did), (0, ANDROID.iter().map(|t| format!("e2e android {t}")).collect()), "{}", r.stdout);
    assert_eq!(last_line(&r)["fresh"], json!(true), "{}", r.stdout);

    // When the trailer says `all`, Then both stages run fresh
    let all = w.commit("Measure everything\n\nE2E-Fresh: all");
    assert_eq!((w.would_run_at("browser", &all), w.would_run_at("android", &all)), (set(&BROWSER), set(&ANDROID)));
    // And at a later commit without it the browser tests are replayed again, and the Android ones run: each loads the update of its own commit
    let later = w.commit("An ordinary commit");
    assert_eq!((w.would_run_at("browser", &later), w.would_run_at("android", &later)), (set(&[]), set(&ANDROID)));
}

#[test]
fn integration_scripts_are_planned_in_the_integration_stage_run_through_nx_and_replayed_when_nothing_changed() {
    let w = Workspace::copy();
    // Given a service package whose test:integration only logs its run; the `cargo -p` it names is what links it to a crate
    let (name, root) = w.roots(&["@app/remote-chat-agent"]).remove(0);
    let manifest = w.path(&format!("{root}/package.json"));
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
    m["scripts"]["test:integration"] = json!(format!("echo '{name} test:integration' >> \"$RAN_LOG\" # cargo test --locked -p rca-core"));
    std::fs::write(&manifest, serde_json::to_string_pretty(&m).unwrap()).unwrap();
    // And a copy that is a git repository, so a change is a commit to plan from
    let base = w.commit("The copy");
    let source = format!("{root}/rs/src/main.rs");
    let only = set(&[format!("{name} test:integration").as_str()]);

    w.with_edit(&source, || {
        // When a file of that package changes in a commit
        assert!(crate::support::git_command().args(["add", &source]).current_dir(w.dir.path()).status().unwrap().success());
        let sha = w.commit("Change the service");
        let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        let plan = last_line(&r);
        // Then the plan lists one integration entry, in integration-tests (after the deploy), for that package's script
        let integration: Vec<(String, Value)> = plan["stages"]
            .as_object()
            .unwrap()
            .iter()
            .flat_map(|(stage, tests)| tests.as_array().unwrap().iter().filter(|t| t["kind"] == "integration").map(move |t| (stage.clone(), json!({ "package": t["package"], "script": t["script"], "why": t["why"] }))))
            .collect();
        assert_eq!(integration, vec![("integration-tests".to_string(), json!({ "package": name, "script": "test:integration", "why": ["changed"] }))], "{plan}");
        // And the stage runs it
        let planned = w.aside.path().join("planned.json");
        let integration_only: Vec<&Value> = plan["stages"]["integration-tests"].as_array().unwrap().iter().filter(|t| t["kind"] == "integration").collect();
        std::fs::write(&planned, json!({ "stages": { "integration-tests": integration_only } }).to_string()).unwrap();
        let (r, did) = w.run_stage_at("integration-tests", &planned, &sha, &[]);
        assert_eq!((r.exit_code, did), (0, only.clone()), "{}\n{}", r.stdout, r.stderr);
        assert_eq!(last_line(&r)["kinds"].as_array().unwrap().iter().map(|k| (k["kind"].clone(), k["target"].clone())).collect::<Vec<_>>(), vec![(json!("integration"), json!("test:integration"))], "{}", r.stdout);

        // When the stage runs again with nothing changed, Then Nx replays it: the log shows no second run
        let (r, did) = w.run_stage_at("integration-tests", &planned, &sha, &[]);
        assert_eq!((r.exit_code, did), (0, ran(&[])), "{}\n{}", r.stdout, r.stderr);
        // When the crate its script names changes, Then it runs again: the plugin links every script's crates
        w.with_edit("libraries/rca-core/src/file_store.rs", || assert_eq!(w.run_stage_at("integration-tests", &planned, &sha, &[]).1, only.clone()));
        // And once the crate is back, it is replayed again
        assert_eq!(w.run_stage_at("integration-tests", &planned, &sha, &[]).1, ran(&[]));
    });
}

#[test]
fn a_crate_with_an_e2e_binary_is_planned_in_the_cli_e2e_stage_and_its_flow_binary_stays_in_flow() {
    let w = Workspace::copy();
    // Given the copy's files tracked (crates are found through the manifests git lists) and a commit that changes a crate holding
    // both tests/flow.rs and tests/e2e.rs
    w.commit("The copy");
    assert!(crate::support::git_command().args(["add", "-A"]).current_dir(w.dir.path()).status().unwrap().success());
    let base = w.commit("The copy, tracked");
    let source = "clis/wf-bench/src/infrastructure/bench.rs";
    w.with_edit(source, || {
        assert!(crate::support::git_command().args(["add", source]).current_dir(w.dir.path()).status().unwrap().success());
        let sha = w.commit("Change the bench");
        // When the changed tests are planned
        let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        let plan = last_line(&r);
        // Then its e2e test is a cli-e2e-tests entry and its flow test a flow-tests entry, both by crate
        let of = |stage: &str, kind: &str| plan["stages"][stage].as_array().unwrap().iter().filter(|t| t["kind"] == kind && t["crate"] == "wf-bench").count();
        assert_eq!((of("cli-e2e-tests", "e2e"), of("flow-tests", "flow"), of("flow-tests", "e2e")), (1, 1, 0), "{plan}");
    });
}

pub(crate) fn last_line(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap_or_else(|_| panic!("{}", r.stdout))
}

#[test]
fn nx_reruns_a_package_or_crate_task_exactly_when_its_sources_or_a_dependency_s_sources_changed() {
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
    for (what, file, expected) in typecheck_cases {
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
    for (what, file, expected) in flow_cases {
        w.with_edit(file, || {
            let got = w.run_stage("flow-tests", &flows, &[]).1;
            if got != expected {
                wrong.push(format!("{what}: {file}\n  got      {got:?}\n  expected {expected:?}"));
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // When only a comment of the CLIs' lockfile changes, Then no crate reruns: each hashes its own slice, none the whole file
    let header = std::fs::read_to_string(w.path("clis/Cargo.lock")).unwrap().lines().next().unwrap().to_string();
    w.with_replace("clis/Cargo.lock", &header, &format!("{header} (a comment)"), || assert_eq!(w.run_stage("flow-tests", &flows, &[]).1, flow(&[], &[]), "a comment in clis/Cargo.lock"));
    // And once each file is back, everything is replayed again
    assert_eq!(w.run_stage("typecheck-lint-unit-tests", &packages, &[]).1, ran(&[]));
    assert_eq!(w.run_stage("flow-tests", &flows, &[]).1, ran(&[]));
}

#[test]
fn a_change_to_only_a_service_s_container_files_or_docs_reruns_none_of_its_typecheck_lint_or_unit_tests() {
    let w = Workspace::copy();
    let tasks = ["typecheck", "lint", "unit"];
    let plan = w.plan("typecheck-lint-unit-tests", ["@app/remote-chat-agent", "@app/leetcode-backend"].iter().flat_map(|p| tasks.iter().map(move |k| json!({ "kind": k, "package": p }))).collect());
    let all = |name: &str, scripts: &[&str]| -> BTreeSet<String> { scripts.iter().map(|s| format!("{name} {s}")).collect() };
    let agent = all("@app/remote-chat-agent", &["typecheck", "lint", "test:unit"]);

    // Given every task passed once
    let (r, did) = w.run_stage("typecheck-lint-unit-tests", &plan, &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert_eq!(did, agent.union(&all("@app/leetcode-backend", &["typecheck", "lint", "test:unit"])).cloned().collect::<BTreeSet<_>>());
    // When only a Dockerfile, a compose file or a doc of the package changes, Then none of them runs again
    let replayed = [
        ("the agent's Dockerfile", "backend/remote-chat-agent/Dockerfile"),
        ("the executor image's Dockerfile", "infra/rca-exec/Dockerfile"),
        ("the agent's compose file", "backend/remote-chat-agent/docker-compose.prod.yml"),
        ("a doc beside the sources", "backend/remote-chat-agent/core/NOTES.md"),
        ("the backend's Dockerfile", "backend/leetcode-backend/Dockerfile"),
        ("the backend's compose file", "backend/leetcode-backend/docker-compose.yml"),
    ];
    for (what, file) in replayed {
        w.with_edit(file, || assert_eq!(w.run_stage("typecheck-lint-unit-tests", &plan, &[]).1, ran(&[]), "{what}: {file}"));
    }
    // And when a source or a test of the package changes, Then its tasks run again
    w.with_edit("backend/remote-chat-agent/tests/e2e/added.ts", || assert_eq!(w.run_stage("typecheck-lint-unit-tests", &plan, &[]).1, agent, "a TypeScript test"));
    w.with_edit("backend/remote-chat-agent/core/src/lib.rs", || assert_eq!(w.run_stage("typecheck-lint-unit-tests", &plan, &[]).1, set(&["@app/remote-chat-agent typecheck", "@app/remote-chat-agent test:unit"]), "a source of a crate the package runs: its dependency, not the package's own file"));
}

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
        let targets = "cargo-integration,replay-t3-core-attachments,replay-t3-core-core_http,replay-t3-core-core_orchestration,replay-t3-core-core_server,replay-t3-core-preview,replay-t3-core-pull_requests,replay-t3-core-schedules,replay-t3-core-terminal,replay-t3-core-vcs,replay-t3-core-workspace";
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
        let targets = "replay-orca-core,replay-orca-map-accounts,replay-orca-map-git,replay-orca-map-terminal,replay-orca-map-workspace";
        let r = w.wf(&["test", "drift", "--projects", "crate-orca-serve", "--targets", targets], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        last_line(&r)["hashes"].clone()
    };
    let before = hash();
    let moved = |file: &str| {
        let mut after = serde_json::Value::Null;
        w.with_edit(file, || after = hash());
        let mut tasks: Vec<String> = before.as_object().unwrap().iter().filter(|(task, h)| after.get(task.as_str()) != Some(h)).map(|(task, _)| task.rsplit(':').next().unwrap().to_string()).collect();
        tasks.sort();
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

#[test]
fn nx_reruns_only_the_replays_of_the_t3_features_whose_files_changed() {
    // Given the hashes of t3-core's replay tasks
    let w = Workspace::copy();
    let hash = || {
        let targets = "replay-t3-core-core_http,replay-t3-core-core_orchestration,replay-t3-core-core_server,replay-t3-core-terminal,replay-t3-core-vcs,replay-t3-core-pull_requests";
        let r = w.wf(&["test", "drift", "--projects", "crate-t3-serve", "--targets", targets], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        last_line(&r)["hashes"].clone()
    };
    let before = hash();
    let moved = |file: &str| {
        let mut after = serde_json::Value::Null;
        w.with_edit(file, || after = hash());
        let mut tasks: Vec<String> = before.as_object().unwrap().iter().filter(|(task, h)| after.get(task.as_str()) != Some(h)).map(|(task, _)| task.rsplit(':').next().unwrap().to_string()).collect();
        tasks.sort();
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
