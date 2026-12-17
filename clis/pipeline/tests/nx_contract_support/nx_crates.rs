//! Rust workspace fixture shared by the Nx contract tests.
use crate::nx_cache::write_script;
use crate::support::{lane_plan, lane_task, node_path, repo_root, run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) type Ran = BTreeSet<String>;
/// What changed, the file, and what must run.
type Case<'a> = (&'a str, &'a str, Ran);
/// A `Cargo.lock` entry: the crate, its registry checksum (none for a workspace member) and what it depends on.
type Locked<'a> = (&'a str, Option<&'a str>, &'a [&'a str]);

pub(crate) const SVC_FLOW: &str = "@fx/svc test:flow";
pub(crate) const SVC_INTEGRATION: &str = "@fx/svc test:integration";
pub(crate) const CHAIN_FLOW: &str = "test chain flow";
const CHAIN_INTEGRATION: &str = "test chain integration !sets::north:: !sets::south::";
pub(crate) const CHAIN_NORTH: &str = "test chain integration sets::north::";
pub(crate) const CHAIN_SOUTH: &str = "test chain integration sets::south::";
pub(crate) const KIT_FLOW: &str = "test kit flow";
pub(crate) const HELPER_FLOW: &str = "test helper flow";
pub(crate) const ALPHA: &str = "test tool flow alpha::";
pub(crate) const BETA: &str = "test tool flow beta::";
pub(crate) const MISC: &str = "test tool flow misc::";
const CLIPPED: [&str; 9] = ["kit", "assets-gen", "tool", "tool-alpha", "chain", "helper", "helper-plugin", "svc", "svc-core"];

pub(crate) fn ran(items: &[&str]) -> Ran {
    items.iter().map(|s| s.to_string()).collect()
}

fn clippy(crates: &[&str]) -> Vec<String> {
    crates.iter().map(|c| format!("clippy {c}")).collect()
}

pub(crate) fn checks(units: &[&str], linted: &[&str]) -> Ran {
    units.iter().map(|u| format!("test {u} unit")).chain(clippy(linted)).collect()
}

pub(crate) fn manifest(name: &str, deps: &str, metadata: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{deps}{metadata}")
}

pub(crate) fn lock(entries: &[Locked]) -> String {
    let mut text = String::from("version = 4\n");
    for (name, checksum, deps) in entries {
        text.push_str(&format!("\n[[package]]\nname = \"{name}\"\nversion = \"{}\"\n", if checksum.is_some() { "1.0.0" } else { "0.1.0" }));
        if let Some(sum) = checksum {
            text.push_str(&format!("source = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"{sum}\"\n"));
        }
        if !deps.is_empty() {
            text.push_str(&format!("dependencies = [{}]\n", deps.iter().map(|d| format!("\"{d}\"")).collect::<Vec<_>>().join(", ")));
        }
    }
    text
}

/// A service package's `test:integration` as the remote chat agent had it, up to its cargo call (the task's folder for the run records, removed first, and the variable
/// that points the suites at it), then a stand-in suite that leaves a trace there and logs the run, as the real cargo test would.
fn svc_integration_script() -> String {
    let setup = r#"D="$PWD/../../.agents/tmp/test-output/remote-chat-agent/test-integration" && rm -rf "$D" && WF_TEST_OUTPUT_DIR="$D" "#;
    let suite = r#"echo "@fx/svc test:integration" >> "$RAN_LOG"; mkdir -p "$WF_TEST_OUTPUT_DIR/svc-suite"; printf "{}" > "$WF_TEST_OUTPUT_DIR/svc-suite/trace.json"; printf "{}" > "$WF_TEST_OUTPUT_DIR/svc-suite/report.json""#;
    // the trailing comment is the cargo call the Nx plugin reads the crate from (`-p <crate>`)
    format!("{setup}sh -c '{suite}' # cargo test --locked -p svc --test integration --manifest-path Cargo.toml")
}

/// Three cargo workspaces: `clis` (kit, tool with flow groups, and tool-alpha and assets-gen nested in what tool reads, and chain, whose
/// integration tests run the service of another workspace and the helper of a third), `libraries` (helper, which tool and svc use, and
/// helper-plugin nested in it) and `backend/svc`, a package opted in as the remote chat agent is.
pub(crate) struct Fixture {
    _dir: tempfile::TempDir,
    pub(crate) ws: PathBuf,
    aside: PathBuf,
    /// What the `platform` input prints (the real one-liner answers for the machine running the test).
    pub(crate) platform: Cell<&'static str>,
}

impl Fixture {
    pub(crate) fn new() -> Fixture {
        let dir = tempfile::Builder::new().prefix("wf-flow-crates-").tempdir().unwrap();
        let (ws, aside) = (dir.path().join("ws"), dir.path().join("aside"));
        std::fs::create_dir_all(aside.join("bin")).unwrap();
        let repo = repo_root();
        put_file(&ws, "nx.json", &std::fs::read_to_string(repo.join("nx.json")).unwrap());
        for file in std::fs::read_dir(repo.join("tooling/nx")).unwrap().flatten() {
            put_file(&ws, &format!("tooling/nx/{}", file.file_name().to_string_lossy()), &std::fs::read_to_string(file.path()).unwrap());
        }
        for path in ["clis/arch-rules/nx-contract-module-owns-only-its-tests.yml", "clis/pipeline/data/package-types.json"] {
            put_file(&ws, path, &std::fs::read_to_string(repo.join(path)).unwrap());
        }
        std::os::unix::fs::symlink(repo.join("node_modules"), ws.join("node_modules")).unwrap();
        put_file(&ws, "package.json", &json!({ "name": "fx-root", "private": true }).to_string());
        put_file(&ws, "pnpm-workspace.yaml", "packages:\n  - backend/*\n");
        put_file(&ws, "pnpm-lock.yaml", "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\n\nimporters:\n\n  .: {}\n\n  backend/svc: {}\n\npackages: {}\n\nsnapshots: {}\n");
        // node, but its platform one-liner (the `platform` input) prints what the case says the machine is
        let node = format!("if [ \"$1\" = -p ] && [ \"${{2#*process.platform}}\" != \"$2\" ]; then echo \"$FX_PLATFORM\"; else exec {} \"$@\"; fi\n", node_path().expect("node on PATH").display());
        write_script(&aside.join("bin/node"), &node);
        // a cargo that logs `<subcommand> <crate>[ <test binary or unit>][ <filter>]`, and refuses `metadata`: CI's plan job has no toolchain
        write_script(
            &aside.join("bin/cargo"),
            r#"[ "$1" = metadata ] && { echo 'the Nx graph must not need cargo' >&2; exit 1; }
sub="$1"; shift; p=""; t=""; f=""
while [ $# -gt 0 ]; do case "$1" in -p) p="$2"; shift;; --test) t=" $2"; shift;; --lib|--bins) t=" unit";; --manifest-path) shift;; --skip) f="$f !$2"; shift;; --) break;; -*) ;; *) f=" $1";; esac; shift; done
# a test run's own arguments after `--`: its filters, and what it skips as `!<filter>`
if [ "$sub" = test ] && [ "$1" = -- ]; then shift; while [ $# -gt 0 ]; do case "$1" in --skip) f="$f !$2"; shift;; -*) ;; *) f="$f $1";; esac; shift; done; fi
echo "$sub $p$t$f" >> "$RAN_LOG"
# an integration run leaves its suite's trace where the task was told to (`WF_TEST_OUTPUT_DIR`), the way the real suites do
if [ "$sub" = test ] && [ -n "$WF_TEST_OUTPUT_DIR" ]; then mkdir -p "$WF_TEST_OUTPUT_DIR/$p-suite"; printf '{"suite":"%s","filter":"%s"}' "$p" "$f" > "$WF_TEST_OUTPUT_DIR/$p-suite/trace.json"; printf '{"schema":1}' > "$WF_TEST_OUTPUT_DIR/$p-suite/report.json"; mkdir -p "$WF_TEST_OUTPUT_DIR/wf-mimic-$p/feature/set"; printf '{"schema":1}' > "$WF_TEST_OUTPUT_DIR/wf-mimic-$p/feature/set/report.json"; fi
"#,
        );

        put_file(&ws, "clis/Cargo.toml", "[workspace]\nmembers = [\"kit\", \"assets/gen\", \"tool\", \"tool/alpha\", \"chain\"]\nresolver = \"2\"\n");
        put_file(&ws, "clis/Cargo.lock", &lock(&[("assets-gen", None, &[]), ("chain", None, &[]), ("kit", None, &["lite-serde"]), ("lite-rand", Some("aaa"), &[]), ("lite-serde", Some("bbb"), &[]), ("tool", None, &["kit", "tool-alpha"]), ("tool-alpha", None, &["lite-rand"])]));
        put_file(&ws, "clis/kit/Cargo.toml", &manifest("kit", "lite-serde = \"1\"\n", ""));
        put_file(&ws, "clis/kit/src/lib.rs", "pub fn one() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {}\n");
        put_file(&ws, "clis/kit/tests/flow.rs", "#[test]\nfn one() {}\n");
        put_file(&ws, "clis/assets/logo.txt", "logo\n");
        put_file(&ws, "clis/assets/gen/Cargo.toml", &manifest("assets-gen", "", ""));
        put_file(&ws, "clis/assets/gen/src/lib.rs", "pub fn gen() {}\n");
        put_file(
            &ws,
            "clis/tool/Cargo.toml",
            &manifest("tool", "kit = { path = \"../kit\" }\ntool-alpha = { path = \"alpha\" }\n", "\n[package.metadata.arch]\ntype = \"rust-cli\"\n[package.metadata.flow]\ninputs = [\"../assets/**\"]\nuses = [\"helper\"]\n"),
        );
        put_file(&ws, "clis/tool/src/main.rs", "fn main() {}\n");
        let mut flow_source = "#[path = \"flow/support/mod.rs\"]\nmod support;\n".to_string();
        for module in ["alpha", "beta", "misc"] {
            flow_source.push_str(&format!("#[path = \"flow_units/testing/{module}.rs\"]\nmod {module};\n"));
            put_file(&ws, &format!("clis/tool/tests/flow_units/testing/{module}.rs"), "#[test]\nfn runs() {}\n");
        }
        put_file(&ws, "clis/tool/tests/flow.rs", &flow_source);
        put_file(&ws, "clis/tool/tests/flow/support/mod.rs", "pub fn tool() {}\n");
        put_file(&ws, "clis/tool/alpha/Cargo.toml", &manifest("tool-alpha", "lite-rand = \"1\"\n", ""));
        put_file(&ws, "clis/tool/alpha/src/lib.rs", "pub fn alpha() {}\n");
        // a chain: its integration tests run the service of another workspace and the helper of a third (as t3-serve's run rca-service and the scripted
        // CLI that exec-testkit builds from its own workspace) and name their rows in a table, its flow tests read none of them
        put_file(&ws, "clis/chain/Cargo.toml", &manifest("chain", "", "\n[package.metadata.integration]\ninputs = [\"../rows/**\"]\nuses = [\"svc\", \"helper\"]\n\n[package.metadata.integration.groups]\nnorth = { filter = \"sets::north::\", files = [\"tests/sets/north/**\"] }\nsouth = { filter = \"sets::south::\", files = [\"tests/sets/south/**\"] }\n"));
        put_file(&ws, "clis/chain/src/main.rs", "fn main() {}\n");
        put_file(&ws, "clis/chain/tests/flow.rs", "#[test]\nfn chains() {}\n");
        put_file(&ws, "clis/chain/tests/integration.rs", "#[test]\nfn runs_the_chain() {}\n");
        put_file(&ws, "clis/chain/tests/sets/north/case.json", "{}\n");
        put_file(&ws, "clis/chain/tests/sets/south/case.json", "{}\n");
        put_file(&ws, "clis/rows/table.json", "{}\n");

        put_file(&ws, "libraries/Cargo.toml", "[workspace]\nmembers = [\"helper\", \"helper/plugin\"]\nresolver = \"2\"\n");
        put_file(&ws, "libraries/.cargo/config.toml", "[build]\ntarget-dir = \"../target\"\n");
        put_file(&ws, "libraries/Cargo.lock", &lock(&[("helper", None, &["lite-clock"]), ("helper-plugin", None, &["lite-json"]), ("lite-clock", Some("ccc"), &[]), ("lite-json", Some("ddd"), &[])]));
        put_file(&ws, "libraries/helper/Cargo.toml", &manifest("helper", "lite-clock = \"1\"\n", ""));
        put_file(&ws, "libraries/helper/src/main.rs", "fn main() {}\n");
        put_file(&ws, "libraries/helper/tests/flow.rs", "#[test]\nfn helps() {}\n");
        put_file(&ws, "libraries/helper/plugin/Cargo.toml", &manifest("helper-plugin", "lite-json = \"1\"\n", ""));
        put_file(&ws, "libraries/helper/plugin/src/lib.rs", "pub fn plug() {}\n");

        // the service package takes the remote chat agent's own `nx` settings: the opt-in and the suites' inputs it gives
        let mut rca: Value = serde_json::from_str(&std::fs::read_to_string(repo.join("backend/remote-chat-agent/package.json")).unwrap()).unwrap();
        rca["nx"]["targets"]["test:integration"] = json!({
            "inputs": ["cargoIntegration", "^rustProduction", { "externalDependencies": [] }],
            "outputs": ["{workspaceRoot}/.agents/tmp/test-output/remote-chat-agent/test-integration"]
        });
        let script = |name: &str, original: &str| format!("echo '@fx/svc {name}' >> \"$RAN_LOG\" # {original}");
        let scripts = json!({
            "test:flow": script("test:flow", "cargo test --locked -p svc --test flow --manifest-path Cargo.toml"),
            "test:integration": svc_integration_script(),
        });
        put_file(&ws, "backend/svc/package.json", &serde_json::to_string_pretty(&json!({ "name": "@fx/svc", "private": true, "scripts": scripts, "nx": rca["nx"] })).unwrap());
        put_file(&ws, "backend/svc/Cargo.toml", "[workspace]\nmembers = [\"core\", \"rs\"]\nresolver = \"2\"\n");
        put_file(&ws, "backend/svc/.cargo/config.toml", "[build]\ntarget-dir = \"../target\"\n");
        put_file(&ws, "backend/svc/Cargo.lock", &lock(&[("lite-time", Some("eee"), &[]), ("svc", None, &["svc-core"]), ("svc-core", None, &["lite-time"])]));
        put_file(&ws, "backend/svc/core/Cargo.toml", &manifest("svc-core", "lite-time = \"1\"\n", ""));
        put_file(&ws, "backend/svc/core/src/lib.rs", "pub fn core() {}\n\n#[cfg(test)]\nmod tests {}\n");
        put_file(&ws, "backend/svc/rs/Cargo.toml", &manifest("svc", "svc-core = { path = \"../core\" }\n", "\n[package.metadata.flow]\ninputs = [\"../tests/fixtures/**\"]\nuses = [\"helper\"]\n"));
        put_file(&ws, "backend/svc/rs/src/main.rs", "fn main() {}\n");
        put_file(&ws, "backend/svc/rs/tests/flow.rs", "#[test]\nfn serves() {}\n");
        put_file(&ws, "backend/svc/rs/tests/integration.rs", "#[test]\nfn answers() {}\n");
        put_file(&ws, "backend/svc/tests/fixtures/session.json", "{}\n");
        put_file(&ws, "backend/svc/tests/e2e/app.test.ts", "export {};\n");
        put_file(&ws, "backend/svc/Dockerfile", "FROM scratch\n");

        // five crates that differ only in how they depend on the CPU, a sixth that depends on the first, and a seventh that does not
        put_file(&ws, "tiers/Cargo.toml", "[workspace]\nmembers = [\"plain\", \"flagged\", \"detected\", \"quoted\", \"waived\", \"leaning\"]\nresolver = \"2\"\n");
        put_file(&ws, "tiers/Cargo.lock", &lock(&[("detected", None, &[]), ("flagged", None, &[]), ("leaning", None, &["flagged"]), ("plain", None, &[]), ("quoted", None, &[]), ("waived", None, &[])]));
        let sources = [
            ("plain", "pub fn id() {}\n\n#[cfg(test)]\nmod tests {}\n", ""),
            ("flagged", "pub fn id() {}\n", "\n[package.metadata.flow]\nplatform = true\n"),
            ("detected", "pub fn wide() -> bool {\n    cfg!(target_pointer_width = \"64\")\n}\n", ""),
            ("quoted", "// #[cfg(target_arch = \"x86_64\")]\n/* cfg!(target_endian = \"little\") /* nested */ */\npub const A: &str = \"cfg!(target_arch = \\\"arm\\\")\";\npub const B: &str = r#\"#[cfg(target_pointer_width = \"32\")]\"#;\npub const C: &str = \"#![cfg(unix)]\";\n#[cfg(unix)]\npub fn os() {}\n#[cfg(target_os = \"linux\")]\npub fn linux() {}\n", ""),
            ("waived", "#[cfg(target_arch = \"wasm32\")]\npub fn id() {}\n", "\n[package.metadata.flow]\n# a hit that is a pointer to code the CPU does not change\nplatform = false\n"),
            ("leaning", "pub fn id() {}\n", ""),
        ];
        for (name, src, metadata) in sources {
            let deps = if name == "leaning" { "flagged = { path = \"../flagged\" }\n" } else { "" };
            put_file(&ws, &format!("tiers/{name}/Cargo.toml"), &manifest(name, deps, metadata));
            put_file(&ws, &format!("tiers/{name}/src/lib.rs"), src);
            put_file(&ws, &format!("tiers/{name}/tests/flow.rs"), "#[test]\nfn runs() {}\n");
        }

        let f = Fixture { _dir: dir, ws, aside, platform: Cell::new("linux-x64") };
        let mut flows = vec![lane_task("flow", "@fx/svc:test:flow", "@fx/svc")];
        flows.extend(["kit", "chain", "helper"].map(|c| lane_task("flow", &format!("crate-{c}:cargo-flow"), &format!("crate-{c}"))));
        flows.extend(["alpha", "beta", "misc"].map(|g| lane_task("flow", &format!("crate-tool:cargo-flow-{g}"), &format!("crate-tool/{g}"))));
        f.plan("flow", &["run:flow"], flows);
        f.plan("integration", &["run:integration"], vec![
            lane_task("integration", "@fx/svc:test:integration", "@fx/svc"),
            lane_task("integration", "crate-chain:cargo-integration", "crate-chain"),
            lane_task("integration", "crate-chain:cargo-integration-north", "crate-chain/north"),
            lane_task("integration", "crate-chain:cargo-integration-south", "crate-chain/south"),
        ]);
        let units = ["kit", "svc-core"].map(|c| lane_task("unit", &format!("crate-{c}:cargo-unit"), &format!("crate-{c}")));
        let clippy = CLIPPED.map(|c| lane_task("clippy", &format!("crate-{c}:cargo-clippy"), &format!("crate-{c}")));
        f.plan("rust-checks", &["on:rust", "run:checks"], units.into_iter().chain(clippy).collect());
        f
    }

    pub(crate) fn plan(&self, lane: &str, tags: &[&str], tests: Vec<Value>) {
        std::fs::write(self.aside.join(format!("{lane}.json")), lane_plan(lane, tags, tests).to_string()).unwrap();
    }

    /// Runs a pinned lane with doubled tasks and returns what ran.
    pub(crate) fn run_lane(&self, lane: &str) -> (RunResult, Ran) {
        let log = self.aside.join("ran.log");
        let _ = std::fs::remove_file(&log);
        std::fs::create_dir_all(self.aside.join("home")).unwrap();
        let plan = self.aside.join(format!("{lane}.json"));
        let opts = RunOpts::default()
            .bin_dir(&self.aside.join("bin"))
            .cwd(&self.ws)
            .timeout(Duration::from_secs(300))
            .env("WF_TEST_REPO", &self.ws.display().to_string())
            .env("HOME", &self.aside.join("home").display().to_string())
            .env("RAN_LOG", &log.display().to_string())
            .env("NX_DAEMON", "false")
            .env("FX_PLATFORM", self.platform.get())
            // the fixture shares the installed node_modules, so pnpm's check before `run` would reinstall it
            .env("pnpm_config_verify_deps_before_run", "false");
        let r = run_wf(&["test", "run", "--lane", lane, "--plan", plan.to_str().unwrap()], &opts);
        let did = std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect();
        (r, did)
    }

    /// What a stage runs; it must pass.
    pub(crate) fn runs(&self, stage: &str) -> Ran {
        let (r, did) = self.run_lane(stage);
        assert_eq!(r.exit_code, 0, "{stage}: {}\n{}", r.stdout, r.stderr);
        did
    }

    /// Appends a comment (or a line) to one file, runs `check`, and puts the file back.
    pub(crate) fn with_edit(&self, rel: &str, check: impl FnOnce()) {
        let file = self.ws.join(rel);
        let before = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let comment = match rel.rsplit('.').next() {
            Some("rs" | "ts") => "// nx trigger case",
            Some("toml" | "lock") => "# nx trigger case",
            _ => "nx trigger case",
        };
        std::fs::write(&file, format!("{before}\n{comment}\n")).unwrap();
        check();
        std::fs::write(&file, before).unwrap();
    }

    /// Replaces one text in a file, runs `check`, and puts the file back.
    pub(crate) fn with_replace(&self, rel: &str, from: &str, to: &str, check: impl FnOnce()) {
        let file = self.ws.join(rel);
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(before.contains(from), "{rel} has no {from}");
        std::fs::write(&file, before.replacen(from, to, 1)).unwrap();
        check();
        std::fs::write(&file, before).unwrap();
    }

    /// Seeds a stage: the first run runs everything, a second runs nothing.
    pub(crate) fn seed(&self, stage: &str, everything: Ran) {
        assert_eq!(self.runs(stage), everything, "{stage}: the first run runs every task");
        assert_eq!(self.runs(stage), ran(&[]), "{stage}: nothing changed, nothing runs");
    }

    pub(crate) fn check_cases(&self, stage: &str, cases: Vec<Case>) {
        for (what, file, expected) in cases {
            self.with_edit(file, || assert_eq!(self.runs(stage), expected, "{stage}, {what}: {file}"));
        }
        assert_eq!(self.runs(stage), ran(&[]), "{stage}: once each file is back, everything replays");
    }
}

pub(crate) fn every_flow() -> Ran {
    ran(&[SVC_FLOW, KIT_FLOW, CHAIN_FLOW, HELPER_FLOW, MISC, ALPHA, BETA])
}

pub(crate) fn every_integration() -> Ran {
    ran(&[SVC_INTEGRATION, CHAIN_INTEGRATION, CHAIN_NORTH, CHAIN_SOUTH])
}

pub(crate) fn chain_integration() -> Ran {
    ran(&[CHAIN_INTEGRATION, CHAIN_NORTH, CHAIN_SOUTH])
}

pub(crate) fn every_check() -> Ran {
    checks(&["kit", "svc-core"], &CLIPPED)
}

pub(crate) fn put_file(ws: &Path, rel: &str, text: &str) {
    std::fs::create_dir_all(ws.join(rel).parent().unwrap()).unwrap();
    std::fs::write(ws.join(rel), text).unwrap();
}
