//! The contract tests use a copy of the real Nx workspace. Task doubles write a log so tests can distinguish execution from replay.
use crate::support::{lane_plan, lane_task, repo_root, run_wf, spawn_bin, RunOpts, RunResult};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(crate) const BROWSER: [&str; 4] = ["app-routes", "editor-typing", "tamil-writing", "voice-edit"];
pub(crate) const ANDROID: [&str; 1] = ["tamil-native"];
pub(crate) const HARNESS: [&str; 2] = ["@tooling/browser-harness", "@tooling/device-frame-ui"];
const NODE_CHECKS: [(&str, &str); 3] = [("typecheck", "typecheck"), ("lint", "lint"), ("unit", "test:unit")];
pub(crate) const SERVICES: [&str; 4] = ["@app/leetcode-auth-cookie-capture", "@app/leetcode-backend", "@app/remote-chat-agent", "@backend/reporting-service"];
pub(crate) const CRATES: [&str; 17] = ["agent-config-sync", "cdp", "cli-http", "harness-flow", "knowledge", "rca-core", "rca-ladder", "wf", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "secrets", "deploy", "wf-tailnet"];

/// A dealt unit (`editor-typing--part-1`) counts as its runbook (`editor-typing`): the contract names runbooks, not their shards.
fn logical_name(test: &str) -> &str {
    test.split_once("--").map_or(test, |(runbook, _)| runbook)
}

fn logical_test(line: &str) -> String {
    match line.strip_prefix("e2e ").and_then(|rest| rest.rsplit_once(' ')) {
        Some((head, test)) => format!("e2e {head} {}", logical_name(test)),
        None => line.to_string(),
    }
}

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

    /// The pnpm package roots whose scripts the fixture doubles.
    pub(crate) fn roots(&self, names: &[&str]) -> Vec<(String, String)> {
        let out = Command::new("pnpm").args(["ls", "-r", "--depth", "-1", "--json"]).current_dir(self.dir.path()).output().unwrap();
        assert!(out.status.success(), "pnpm workspace: {}", String::from_utf8_lossy(&out.stderr));
        let packages: Vec<Value> = serde_json::from_slice(&out.stdout).expect("pnpm lists workspace packages as JSON");
        let root = self.dir.path().canonicalize().unwrap();
        names.iter().map(|name| {
            let package = packages.iter().find(|p| p["name"] == *name).unwrap_or_else(|| panic!("no workspace package {name}"));
            let path = Path::new(package["path"].as_str().expect("pnpm names the package path")).canonicalize().unwrap();
            let relative = path.strip_prefix(&root).expect("package is under the fixture workspace");
            (name.to_string(), relative.to_str().expect("UTF-8 package path").to_string())
        }).collect()
    }

    fn run_options(&self) -> RunOpts {
        RunOpts::default().bin_dir(&self.bin).cwd(self.dir.path()).timeout(Duration::from_secs(300)).env("WF_TEST_REPO", &self.dir.path().display().to_string()).env("RAN_LOG", &self.log.display().to_string()).env("NX_DAEMON", "false").env("WF_NX_WHY", "0")
            // the copy shares the installed node_modules, so pnpm's check before `run` would reinstall it
            .env("pnpm_config_verify_deps_before_run", "false")
            .env("WF_E2E_BIN", &self.bin.join("wf").display().to_string())
    }

    pub(crate) fn wf(&self, args: &[&str], env: &[(&str, &str)]) -> RunResult {
        let mut opts = self.run_options();
        for (k, v) in env {
            opts = opts.env(k, v);
        }
        run_wf(args, &opts)
    }

    pub(crate) fn run_node_checks(&self, projects: &[&str]) -> BTreeSet<String> {
        let _ = std::fs::remove_file(&self.log);
        let targets = NODE_CHECKS.map(|(_, target)| target).join(",");
        let projects = projects.join(",");
        let args = ["run-many", "-t", &targets, "-p", &projects, "--parallel=4", "--outputStyle=stream"];
        let opts = self.run_options().env("NX_ISOLATE_PLUGINS", "false").env("NX_NO_CLOUD", "true");
        let mut nx = spawn_bin(&self.path("node_modules/.bin/nx"), &args, &opts);
        assert_eq!(nx.wait(Duration::from_secs(300)), Some(0), "{}", nx.out());
        self.ran_tasks()
    }

    fn ran_tasks(&self) -> BTreeSet<String> {
        match std::fs::read_to_string(&self.log) {
            Ok(log) => log.lines().map(logical_test).collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeSet::new(),
            Err(error) => panic!("{}: {error}", self.log.display()),
        }
    }

    pub(crate) fn plan(&self, lane: &str, tags: &[&str], tests: Vec<Value>) -> PathBuf {
        let file = self.aside.path().join(format!("{lane}.json"));
        std::fs::write(&file, lane_plan(lane, tags, tests).to_string()).unwrap();
        file
    }

    /// The tests a runbook is dealt as: itself, or one per `units:` entry when its header says `deal: units` (named as `tooling/nx/lua.ts` names them).
    pub(crate) fn dealt_tests(&self, name: &str) -> Vec<String> {
        let header = std::fs::read_to_string(self.path(&format!("e2e/{name}.lua"))).unwrap_or_default();
        let field = |key: &str| header.lines().take_while(|line| !line.starts_with("---]]")).find_map(|line| line.strip_prefix(&format!("{key}:"))).map(|v| v.trim().to_string());
        let units: Vec<String> = field("units").unwrap_or_default().split(';').map(str::trim).filter(|u| !u.is_empty()).map(str::to_string).collect();
        if field("deal").as_deref() != Some("units") || units.len() < 2 {
            return vec![name.to_string()];
        }
        units.iter().map(|unit| format!("{name}--{}", unit.split_whitespace().map(|pair| pair.replace(['=', '/', ' '], "-")).collect::<Vec<_>>().join("-"))).collect()
    }

    pub(crate) fn e2e_plan(&self, platform: &str) -> PathBuf {
        let names: &[&str] = if platform == "browser" { &BROWSER } else { &ANDROID };
        let tests = names.iter().flat_map(|name| self.dealt_tests(name)).map(|name| json!({"kind": "e2e", "platform": platform, "name": name, "nxTask": format!("e2e-{name}:e2e-{platform}"), "unit": name})).collect();
        self.plan(platform, &[&format!("on:{platform}")], tests)
    }

    /// The e2e tests the stage would run now (`--probe`: Nx's verdict, nothing runs), at the commit the stages ran at.
    pub(crate) fn would_run(&self, platform: &str) -> BTreeSet<String> {
        self.would_run_at(platform, "seeded")
    }

    /// The same at `sha`: a native test is keyed by the commit whose update it loads, and a trailer is read from that commit.
    pub(crate) fn would_run_at(&self, platform: &str, sha: &str) -> BTreeSet<String> {
        let plan = self.e2e_plan(platform);
        let r = self.wf(&["test", "run", "--lane", platform, "--plan", plan.to_str().unwrap(), "--sha", sha, "--probe"], &[]);
        assert_eq!(r.exit_code, 0, "probe {platform}: {}\n{}", r.stdout, r.stderr);
        let v: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
        v["ran"].as_array().unwrap().iter().map(|t| logical_name(t.as_str().unwrap()).to_string()).collect()
    }

    /// Runs the pinned lane through Nx with doubled tasks and returns what ran.
    pub(crate) fn run_lane(&self, lane: &str, plan: &Path, env: &[(&str, &str)]) -> (RunResult, BTreeSet<String>) {
        self.run_lane_at(lane, plan, "seeded", env)
    }

    pub(crate) fn run_lane_at(&self, lane: &str, plan: &Path, sha: &str, env: &[(&str, &str)]) -> (RunResult, BTreeSet<String>) {
        let _ = std::fs::remove_file(&self.log);
        let out = self.aside.path().join(format!("out-{lane}"));
        let r = self.wf(&["test", "run", "--lane", lane, "--plan", plan.to_str().unwrap(), "--sha", sha, "--out", out.to_str().unwrap()], env);
        (r, self.ran_tasks())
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
    w.plan("node-checks", &["on:node", "run:checks"], checks(&HARNESS))
}

pub(crate) fn checks(projects: &[&str]) -> Vec<Value> {
    projects.iter().flat_map(|project| NODE_CHECKS
        .map(|(kind, target)| lane_task(kind, &format!("{project}:{target}"), project))).collect()
}

pub(crate) fn flow_plan(w: &Workspace) -> PathBuf {
    let mut tests: Vec<Value> = SERVICES.iter().map(|p| lane_task("flow", &format!("{p}:test:flow"), p)).collect();
    for krate in CRATES {
        let project = format!("crate-{krate}");
        let units = w.path(&format!("clis/{krate}/tests/flow_units"));
        if units.is_dir() {
            let mut modules: Vec<_> = std::fs::read_dir(units).unwrap().flat_map(|layer| {
                std::fs::read_dir(layer.unwrap().path()).unwrap().map(|entry| entry.unwrap().path())
            }).collect();
            modules.sort();
            tests.extend(modules.iter().map(|file| {
                let module = file.file_stem().unwrap().to_str().unwrap();
                lane_task("flow", &format!("{project}:cargo-flow-{module}"), &format!("{project}/{module}"))
            }));
        } else {
            tests.push(lane_task("flow", &format!("{project}:cargo-flow"), &project));
        }
    }
    w.plan("flow", &["run:flow"], tests)
}

pub(crate) fn ran(lines: &[String]) -> BTreeSet<String> {
    lines.iter().cloned().collect()
}

pub(crate) fn last_line(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap_or_else(|_| panic!("{}", r.stdout))
}
