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

pub(crate) const BROWSER: [&str; 4] = ["app-routes", "editor-typing", "tamil-writing", "voice-edit"];
pub(crate) const ANDROID: [&str; 1] = ["tamil-native"];
pub(crate) const HARNESS: [&str; 2] = ["@tooling/browser-harness", "@tooling/device-frame-ui"];
pub(crate) const SERVICES: [&str; 4] = ["@app/leetcode-auth-cookie-capture", "@app/leetcode-backend", "@app/remote-chat-agent", "@backend/reporting-service"];
pub(crate) const CRATES: [&str; 17] = ["agent-config-sync", "cdp", "cli-http", "harness-flow", "knowledge", "rca-core", "rca-ladder", "wf", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "secrets", "deploy", "wf-tailnet"];

pub(crate) struct Workspace {
    pub(crate) dir: tempfile::TempDir,
    /// The doubles, plans, logs and run dirs: outside the workspace, so they are no project's files.
    pub(crate) aside: tempfile::TempDir,
    pub(crate) bin: PathBuf,
    pub(crate) log: PathBuf,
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

    pub(crate) fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    /// Project name to root, from the real graph.
    pub(crate) fn roots(&self, names: &[&str]) -> Vec<(String, String)> {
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

    pub(crate) fn plan(&self, stage: &str, tests: Vec<Value>) -> PathBuf {
        let file = self.aside.path().join(format!("{stage}.json"));
        std::fs::write(&file, json!({ "stages": { stage: tests } }).to_string()).unwrap();
        file
    }

    pub(crate) fn e2e_plan(&self, platform: &str) -> PathBuf {
        let names: &[&str] = if platform == "browser" { &BROWSER } else { &ANDROID };
        self.plan(&format!("{platform}-e2e-tests"), names.iter().map(|n| json!({ "kind": "e2e", "name": n })).collect())
    }

    /// The e2e tests the stage would run now (`--probe`: Nx's verdict, nothing runs), at the commit the stages ran at.
    pub(crate) fn would_run(&self, platform: &str) -> BTreeSet<String> {
        self.would_run_at(platform, "seeded")
    }

    /// The same at `sha`: a native test is keyed by the commit whose update it loads, and a trailer is read from that commit.
    pub(crate) fn would_run_at(&self, platform: &str, sha: &str) -> BTreeSet<String> {
        let plan = self.e2e_plan(platform);
        let r = self.wf(&["test", "run", "--stage", &format!("{platform}-e2e-tests"), "--plan", plan.to_str().unwrap(), "--sha", sha, "--probe"], &[]);
        assert_eq!(r.exit_code, 0, "probe {platform}: {}\n{}", r.stdout, r.stderr);
        let v: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
        v["ran"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect()
    }

    /// Runs a stage for real (the work doubled) and returns what ran, from the log.
    pub(crate) fn run_stage(&self, stage: &str, plan: &Path, env: &[(&str, &str)]) -> (RunResult, BTreeSet<String>) {
        self.run_stage_at(stage, plan, "seeded", env)
    }

    pub(crate) fn run_stage_at(&self, stage: &str, plan: &Path, sha: &str, env: &[(&str, &str)]) -> (RunResult, BTreeSet<String>) {
        let _ = std::fs::remove_file(&self.log);
        let out = self.aside.path().join(format!("out-{stage}"));
        let r = self.wf(&["test", "run", "--stage", stage, "--plan", plan.to_str().unwrap(), "--sha", sha, "--out", out.to_str().unwrap()], env);
        let ran = std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect();
        (r, ran)
    }

    /// Commits nothing with `message` at the copy's head (the first call makes the copy a git repository) and returns the sha.
    pub(crate) fn commit(&self, message: &str) -> String {
        let git = |args: &[&str]| crate::support::git_command().args(args).current_dir(self.dir.path()).output().unwrap();
        if !self.path(".git").exists() {
            git(&["init", "-q"]);
        }
        let done = git(&["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", message]);
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout).trim().to_string()
    }

    /// Replaces one text in a file, runs `check`, and puts the file back.
    pub(crate) fn with_replace(&self, rel: &str, from: &str, to: &str, check: impl FnOnce()) {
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

pub(crate) fn package_plan(w: &Workspace) -> PathBuf {
    let mut tests = Vec::new();
    for kind in ["typecheck", "lint", "unit"] {
        tests.extend(HARNESS.iter().map(|p| json!({ "kind": kind, "package": p })));
    }
    w.plan("typecheck-lint-unit-tests", tests)
}

pub(crate) fn flow_plan(w: &Workspace) -> PathBuf {
    let mut tests: Vec<Value> = SERVICES.iter().map(|p| json!({ "kind": "flow", "package": p })).collect();
    tests.extend(CRATES.iter().map(|c| json!({ "kind": "flow", "crate": c })));
    w.plan("flow-tests", tests)
}

pub(crate) fn ran(lines: &[String]) -> BTreeSet<String> {
    lines.iter().cloned().collect()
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
