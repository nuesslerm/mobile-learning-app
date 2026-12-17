//! The Nx cache's hashing contract: the sandbox and the runner hash alike, a sandbox pass replays on CI, a change two crates down
//! reruns the dependant, and what a task reads outside its project moves its hash. Split from `nx_cache.rs` so the halves are
//! units the shards deal out separately.
use crate::nx_cache::{last_line, ran, set, write_script, Workspace};
use crate::nx_crates::put_file;
use crate::support::{lane_plan, lane_task, node_path, repo_root, run_wf, RunOpts, RunResult};
use blob_cache::infrastructure::DirStore;
use blob_cache::domain::{Budget, Degraded, Generation, Key};
use blob_cache::ports::{BlobStore, PutOutcome, StoreError};
use blob_cache::{Cache, NxServer, Served, Writes};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// One place tasks are hashed: its own checkout, HOME, PATH, browsers directory and platform, and the tools a task's runtime
/// inputs call (`FX_NODE`, `FX_PNPM`, `FX_RUSTC`, `FX_PLATFORM` say what they print). The workspace is a small fixture with the
/// repository's own `nx.json` and plugins and the real Nx: one pure TypeScript package (every cached script), a package whose
/// script builds Rust, a crate with a flow test, and one browser and one Android e2e test.
struct Site {
    _dir: tempfile::TempDir,
    ws: PathBuf,
    bin: PathBuf,
    browsers: PathBuf,
    path_extra: &'static str,
}

impl Site {
    fn new(name: &str, path_extra: &'static str) -> Site {
        let dir = tempfile::Builder::new().prefix(&format!("wf-flow-hash-{name}-")).tempdir().unwrap();
        let (ws, bin, browsers) = (dir.path().join("checkout"), dir.path().join("bin"), dir.path().join("browsers"));
        for d in [&ws, &bin, &browsers.join("chromium-1200"), &dir.path().join("home")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let repo = repo_root();
        std::fs::copy(repo.join("nx.json"), ws.join("nx.json")).unwrap();
        // the plugins and every script their inputs run
        for file in std::fs::read_dir(repo.join("tooling/nx")).unwrap().flatten() {
            put_file(&ws, &format!("tooling/nx/{}", file.file_name().to_string_lossy()), &std::fs::read_to_string(file.path()).unwrap());
        }
        std::os::unix::fs::symlink(repo.join("node_modules"), ws.join("node_modules")).unwrap();
        let scripts = |names: &[&str]| -> Value { names.iter().map(|n| (n.to_string(), json!("true"))).collect::<serde_json::Map<_, _>>().into() };
        put_file(&ws, "package.json", &json!({ "name": "fx-root", "private": true }).to_string());
        put_file(&ws, "pnpm-workspace.yaml", "packages:\n  - libraries/*\n  - clis/*\n  - frontend/*\n");
        put_file(&ws, "pnpm-lock.yaml", "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\n\nimporters:\n\n  .: {}\n\n  clis/native: {}\n\n  frontend/mla-tamagui: {}\n\n  libraries/pure: {}\n\npackages: {}\n\nsnapshots: {}\n");
        put_file(&ws, "mise.toml", "[tools]\nnode = \"24.13.1\"\npnpm = \"11.5.2\"\n");
        put_file(&ws, "libraries/pure/package.json", &json!({ "name": "@fx/pure", "scripts": scripts(&["lint", "typecheck", "test:unit", "test:flow"]) }).to_string());
        put_file(&ws, "libraries/pure/src/index.ts", "export const one = 1;\n");
        put_file(&ws, "clis/native/package.json", &json!({ "name": "@fx/native", "scripts": { "test:flow": "cargo test --locked -p fx-crate --test flow --manifest-path ../Cargo.toml" } }).to_string());
        put_file(&ws, "clis/Cargo.toml", "[workspace]\nmembers = [\"fx-crate\"]\nresolver = \"2\"\n");
        put_file(&ws, "clis/fx-crate/Cargo.toml", "[package]\nname = \"fx-crate\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        put_file(&ws, "clis/fx-crate/src/lib.rs", "pub fn one() -> u8 {\n    1\n}\n");
        put_file(&ws, "clis/fx-crate/tests/flow.rs", "#[test]\nfn one() {}\n");
        put_file(&ws, "frontend/mla-tamagui/package.json", &json!({ "name": "mla-tamagui", "scripts": { "export:web": "true" } }).to_string());
        put_file(&ws, "frontend/mla-tamagui/app/index.tsx", "export default 1;\n");
        put_file(&ws, "e2e/web.lua", "--[[---\nplatform: browser\nfeatures: *\n---]]\nprint(1)\n");
        put_file(&ws, "e2e/phone.lua", "--[[---\nplatform: android\nfeatures: *\n---]]\nprint(1)\n");
        put_file(&ws, "docs/note.md", "a note\n");
        // the tools a runtime input runs: node answers --version and the platform one-liner (the `platform` input) and otherwise is the real one
        write_script(&bin.join("pnpm"), "echo \"$FX_PNPM\"\n");
        write_script(&bin.join("rustc"), "echo \"rustc $FX_RUSTC (2d8144b78 2026-07-07)\"\n");
        write_script(&bin.join("node"), &format!("if [ \"$1\" = --version ]; then echo \"v$FX_NODE\"; elif [ \"$1\" = -p ] && [ \"${{2#*process.platform}}\" != \"$2\" ]; then echo \"$FX_PLATFORM\"; else exec {} \"$@\"; fi\n", node_path().expect("node on PATH").display()));
        Site { _dir: dir, ws, bin, browsers, path_extra }
    }

    /// `wf test drift <args>` here, with the tools at the given versions; the exit code and the JSON it printed.
    fn drift(&self, args: &[&str], tools: &[(&str, &str)]) -> (i32, Value) {
        let home = self.ws.parent().unwrap().join("home");
        let path = format!("{}:{}:{}", self.bin.display(), self.path_extra, std::env::var("PATH").unwrap_or_default());
        let mut opts = RunOpts::default().cwd(&self.ws).timeout(Duration::from_secs(180)).env("WF_TEST_REPO", &self.ws.display().to_string()).env("WF_NX_WHY", "0").env("HOME", &home.display().to_string()).env("PATH", &path).env("PLAYWRIGHT_BROWSERS_PATH", &self.browsers.display().to_string());
        for (k, v) in [("FX_NODE", "24.13.1"), ("FX_PNPM", "11.5.2"), ("FX_RUSTC", "1.97.0"), ("FX_PLATFORM", "linux-x64")] {
            opts = opts.env(k, v);
        }
        for (k, v) in tools {
            opts = opts.env(k, v);
        }
        let mut full = vec!["test", "drift"];
        full.extend_from_slice(args);
        let r = run_wf(&full, &opts);
        (r.exit_code, serde_json::from_str(r.stdout.trim().lines().last().unwrap_or_default()).unwrap_or_else(|_| panic!("{}\n{}", r.stdout, r.stderr)))
    }
}

/// The tasks a report names as drifted, each with the inputs that differ.
fn drifted(report: &Value) -> BTreeMap<String, BTreeSet<String>> {
    report["drifted"].as_array().unwrap().iter().map(|d| (d["task"].as_str().unwrap().to_string(), d["inputs"].as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect())).collect()
}

fn caused_by(tasks: &[&str], inputs: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    tasks.iter().map(|t| (t.to_string(), inputs.iter().map(|i| i.to_string()).collect())).collect()
}

#[test]
fn typescript_file_inventory_keeps_native_hashes_stable() {
    // Given a workspace with separate compiler options and a file inventory
    let site = Site::new("tsconfig", "");
    for config in ["tsconfig.json", "tsconfig.base.json"] {
        std::fs::copy(repo_root().join(config), site.ws.join(config)).unwrap();
    }
    let table = site.ws.parent().unwrap().join("hashes.json");
    let drift = |mode: &str| site.drift(&[mode, table.to_str().unwrap(), "--projects", "@fx/pure,crate-fx-crate", "--targets", "typecheck,cargo-clippy"], &[]);
    let (code, saved) = drift("--save");
    assert_eq!((code, &saved["tasks"]), (0, &json!(2)), "{saved}");

    // When the TypeScript file inventory changes
    let inventory = site.ws.join("tsconfig.json");
    let mut config: Value = serde_json::from_slice(&std::fs::read(&inventory).unwrap()).unwrap();
    config["include"].as_array_mut().unwrap().push(json!("clis/extra/**/*.mts"));
    std::fs::write(inventory, config.to_string()).unwrap();

    // Then only the TypeScript target has a different hash
    let (code, report) = drift("--against");
    assert_eq!((code, &report["same"]), (1, &json!(1)), "{report}");
    assert_eq!(drifted(&report).into_keys().collect::<Vec<_>>(), ["@fx/pure:typecheck"], "{report}");
}

#[test]
fn the_sandbox_and_the_runner_hash_alike() {
    const PURE: [&str; 4] = ["@fx/pure:lint", "@fx/pure:test:flow", "@fx/pure:test:unit", "@fx/pure:typecheck"];
    const NATIVE: [&str; 3] = ["@fx/native:test:flow", "crate-fx-crate:cargo-clippy", "crate-fx-crate:cargo-flow"];
    // Given the same commit checked out in the sandbox and on the CI runner, each with its own directory, HOME, PATH and browsers
    let (sandbox, runner) = (Site::new("sandbox", "/opt/sandbox/bin"), Site::new("runner", "/usr/local/runner/bin:/home/runner/.cargo/bin"));
    // And the sandbox hashed every cached task of the fixture
    let table = sandbox.ws.parent().unwrap().join("hashes.json");
    let (code, saved) = sandbox.drift(&["--save", table.to_str().unwrap()], &[]);
    assert_eq!((code, saved["tasks"].clone()), (0, json!(10)), "{saved}");
    // Then no input of a task names a path of the checkout: the hash would not mean the same elsewhere
    let text = std::fs::read_to_string(&table).unwrap();
    assert!(!text.contains(sandbox.ws.parent().unwrap().to_str().unwrap()), "an absolute path is hashed");
    let against = |site: &Site, tools: &[(&str, &str)]| site.drift(&["--against", table.to_str().unwrap()], tools);

    // When the runner differs in directory, HOME, PATH and the browsers' directory only, Then every task hashes alike
    let (code, report) = against(&runner, &[]);
    assert_eq!((code, report["ok"].clone(), report["same"].clone()), (0, json!(true), json!(10)), "{report}");
    // And a doc no project reads changes nothing
    put_file(&runner.ws, "docs/note.md", "another note\n");
    let (code, report) = against(&runner, &[]);
    assert_eq!((code, report["ok"].clone()), (0, json!(true)), "{report}");

    // When the runner is another platform, Then only the Expo export needs a platform-specific result
    let (code, report) = against(&runner, &[("FX_PLATFORM", "linux-arm64")]);
    let export = ["mla-tamagui:export:web"];
    assert_eq!((code, report["same"].clone(), drifted(&report)), (1, json!(9), caused_by(&export, &["runtime:node -p \"process.platform+'-'+process.arch\""])), "{report}");

    // When Node and pnpm are other versions, Then the tasks run by pnpm differ, naming each, and the crate's does not
    let (code, report) = against(&runner, &[("FX_NODE", "24.14.0"), ("FX_PNPM", "11.6.0")]);
    let expected = caused_by(&[&PURE[..], &NATIVE[..1], &export[..]].concat(), &["runtime:node --version", "runtime:pnpm --version"]);
    assert_eq!((code, drifted(&report)), (1, expected), "{report}");
    assert_eq!(report["causes"]["runtime:node --version"], json!({ "kind": "runtime", "mine": "v24.14.0", "theirs": "v24.13.1", "tasks": 6 }), "{report}");

    // When the Rust toolchain differs, Then the native tasks differ and the TypeScript ones do not
    let (code, report) = against(&runner, &[("FX_RUSTC", "1.98.0")]);
    assert_eq!((code, drifted(&report)), (1, caused_by(&NATIVE, &["runtime:rustc --version"])), "{report}");

    // When the runner's flow run left golden screenshots in the app, Then no task differs: they are outputs, not inputs
    put_file(&runner.ws, "frontend/mla-tamagui/.flow-goldens/light/snapshots/a/final.png", "pixels\n");
    let (code, report) = against(&runner, &[]);
    assert_eq!((code, report["ok"].clone(), report["same"].clone()), (0, json!(true), json!(10)), "{report}");
    std::fs::remove_dir_all(runner.ws.join("frontend/mla-tamagui/.flow-goldens")).unwrap();

    // When the export bakes another Better Stack token, Then only its environment digest differs
    let (code, report) = against(&runner, &[("EXPO_PUBLIC_BETTERSTACK_TOKEN", "another")]);
    assert_eq!((code, drifted(&report)), (1, caused_by(&export, &["runtime:node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON tooling/nx/expo-env.ts"])), "{report}");

    // When the runner hashes fewer targets than the table holds, Then the report is red but --blocking is not: nothing both sides hash differs
    let (code, report) = runner.drift(&["--against", table.to_str().unwrap(), "--projects", "@fx/pure", "--targets", "test:unit"], &[]);
    assert_eq!((code, report["onlyThere"].as_array().map_or(0, Vec::len) > 0, report["blocking"].clone()), (1, true, json!([])), "{report}");
    let (code, _) = runner.drift(&["--against", table.to_str().unwrap(), "--projects", "@fx/pure", "--targets", "test:unit", "--blocking"], &[]);
    assert_eq!(code, 0);
    // And a Node of another version blocks, naming the input
    let (code, report) = runner.drift(&["--against", table.to_str().unwrap(), "--blocking"], &[("FX_NODE", "24.14.0")]);
    assert_eq!(code, 1, "{report}");
    assert!(report["blocking"].as_array().unwrap().iter().any(|i| i == "runtime:node --version"), "{report}");

    // When the runner has a newer Chromium, Then only the browser test differs
    std::fs::create_dir(runner.browsers.join("chromium-1201")).unwrap();
    let (code, report) = against(&runner, &[]);
    assert_eq!((code, drifted(&report)), (1, caused_by(&["e2e-web:e2e-browser"], &["runtime:node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON tooling/nx/chromium-build.ts"])), "{report}");
    assert_eq!(report["causes"]["runtime:node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON tooling/nx/chromium-build.ts"]["mine"], json!("chromium-1201"), "{report}");
    std::fs::remove_dir(runner.browsers.join("chromium-1201")).unwrap();

    // When a source file of the pure package differs, Then exactly that package's tasks differ, on its files
    put_file(&runner.ws, "libraries/pure/src/index.ts", "export const one = 2;\n");
    let (code, report) = against(&runner, &[]);
    assert_eq!((code, drifted(&report).keys().cloned().collect::<Vec<_>>()), (1, PURE.iter().map(|t| t.to_string()).collect::<Vec<_>>()), "{report}");
    assert!(report["causes"].as_object().unwrap().values().all(|c| c["kind"] == "files"), "{report}");

    // And the node pin check says which tool is not the one mise.toml pins
    let (code, report) = sandbox.drift(&["--pins"], &[("FX_NODE", "22.22.0")]);
    assert_eq!((code, report["pins"][0].clone()), (1, json!({ "tool": "node", "pinned": "24.13.1", "actual": "22.22.0", "ok": false })), "{report}");
    assert_eq!(sandbox.drift(&["--pins"], &[]).0, 0);
}

/// The first `name` on the test process's own PATH.
fn tool_path(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|dir| dir.join(name)).find(|p| p.is_file()).unwrap_or_else(|| panic!("{name} on PATH"))
}

/// A directory store that counts what reaches it.
struct Counting {
    inner: DirStore,
    puts: AtomicU64,
}

impl BlobStore for Counting {
    fn get(&self, key: &Key) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.get(key)
    }

    fn put(&self, key: &Key, body: &[u8], if_absent: bool) -> Result<PutOutcome, StoreError> {
        self.puts.fetch_add(1, Ordering::SeqCst);
        self.inner.put(key, body, if_absent)
    }

    fn exists(&self, key: &Key) -> Result<bool, StoreError> {
        self.inner.exists(key)
    }
}

impl Site {
    /// The fixture's pure package logs each task it runs to `$RAN_LOG`, and `pnpm` really runs its scripts (the hashes still
    /// see the versions `FX_PNPM` and `FX_NODE` give): what a replay must not do again.
    fn logging(name: &str, path_extra: &'static str) -> Site {
        let site = Site::new(name, path_extra);
        let scripts: serde_json::Map<String, Value> = ["lint", "typecheck", "test:unit", "test:flow"].iter().map(|s| (s.to_string(), json!(format!("echo '@fx/pure {s}' >> \"$RAN_LOG\"")))).collect();
        put_file(&site.ws, "libraries/pure/package.json", &json!({ "name": "@fx/pure", "scripts": scripts }).to_string());
        write_script(&site.bin.join("pnpm"), &format!("if [ \"$1\" = --version ]; then echo \"$FX_PNPM\"; else exec {} \"$@\"; fi\n", tool_path("pnpm").display()));
        site
    }

    /// `wf <args>` in this site, with `env` added to what the site runs in.
    fn wf(&self, args: &[&str], env: &[(&str, String)]) -> RunResult {
        let aside = self.ws.parent().unwrap();
        let path = format!("{}:{}:{}", self.bin.display(), self.path_extra, std::env::var("PATH").unwrap_or_default());
        let mut opts = RunOpts::default()
            .cwd(&self.ws)
            .timeout(Duration::from_secs(300))
            .env("WF_TEST_REPO", &self.ws.display().to_string())
            .env("HOME", &aside.join("home").display().to_string())
            .env("PATH", &path)
            .env("PLAYWRIGHT_BROWSERS_PATH", &self.browsers.display().to_string())
            .env("RAN_LOG", &aside.join("ran.log").display().to_string())
            .env("NX_DAEMON", "false").env("WF_NX_WHY", "0")
            .env("pnpm_config_verify_deps_before_run", "false");
        for (k, v) in [("FX_NODE", "22.22.0"), ("FX_PNPM", "11.5.2"), ("FX_RUSTC", "1.97.0"), ("FX_PLATFORM", "linux-x64")] {
            opts = opts.env(k, v);
        }
        for (k, v) in env {
            opts = opts.env(k, v);
        }
        run_wf(args, &opts)
    }

    /// The pinned tasks of a lane; what ran, from the log (a replay prints the same output, so the log
    /// says what ran).
    fn run_plan(&self, lane: &str, plan: &Value, env: &[(&str, String)]) -> (RunResult, BTreeSet<String>) {
        let aside = self.ws.parent().unwrap();
        let (log, file, out) = (aside.join("ran.log"), aside.join("plan.json"), aside.join("out"));
        std::fs::write(&file, plan.to_string()).unwrap();
        let _ = std::fs::remove_file(&log);
        let r = self.wf(&["test", "run", "--lane", lane, "--plan", file.to_str().unwrap(), "--sha", "seeded", "--out", out.to_str().unwrap()], env);
        let ran = std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect();
        (r, ran)
    }

    /// The typecheck, lint and unit tasks of the pure package.
    fn stage(&self, env: &[(&str, String)]) -> (RunResult, BTreeSet<String>) {
        let plan = lane_plan("node-checks", &["on:node", "run:checks"], vec![
            lane_task("typecheck", "@fx/pure:typecheck", "@fx/pure"),
            lane_task("lint", "@fx/pure:lint", "@fx/pure"),
            lane_task("unit", "@fx/pure:test:unit", "@fx/pure"),
        ]);
        self.run_plan("node-checks", &plan, env)
    }
}

/// The entries the shim left in a directory store.
fn nx_entries(store: &Path) -> usize {
    std::fs::read_dir(store.join("nx/g0")).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count()
}

fn shim<S: BlobStore + 'static>(store: S, writes: Writes) -> (NxServer, Arc<Cache<S>>) {
    let cache = Arc::new(Cache::with_generation(store, Budget::committed().clone(), writes, Generation(0)));
    (NxServer::start(cache.clone()).expect("the shim listens"), cache)
}

/// A proxy address that nothing listens on: a call that is sent through it fails at once.
fn dead_proxy() -> String {
    format!("http://127.0.0.1:{}", std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port())
}

#[test]
fn a_sandbox_pass_replays_on_ci() {
    let aside = tempfile::Builder::new().prefix("wf-flow-blob-").tempdir().unwrap();
    let store = aside.path().join("store");
    let tasks: BTreeSet<String> = ["typecheck", "lint", "test:unit"].iter().map(|s| format!("@fx/pure {s}")).collect();
    let (sandbox, runner) = (Site::logging("sandbox", "/opt/sandbox/bin"), Site::logging("runner", "/usr/local/runner/bin:/home/runner/.cargo/bin"));
    let expect_run = |what: &str, (r, ran): (RunResult, BTreeSet<String>), ran_expected: &BTreeSet<String>| {
        assert_eq!((r.exit_code, &ran), (0, ran_expected), "{what}\n{}\n{}", r.stdout, r.stderr);
    };

    // Given the same commit in the sandbox and on the runner, each with its own checkout, HOME, PATH and no .nx/cache, and one store
    assert!(!sandbox.ws.join(".nx").exists() && !runner.ws.join(".nx").exists());
    // When the sandbox runs the stage with writes allowed, Then every task ran and the store holds one entry for each
    let (server, cache) = shim(DirStore::new(&store), Writes::Allowed);
    expect_run("sandbox", sandbox.stage(&server.env(None)), &tasks);
    assert_eq!((nx_entries(&store), server.served(), cache.stats().puts), (3, Served { gets: 3, puts: 3 }, 3));
    server.stop();

    // When the runner runs it at the same commit, Then all three replay from the store: nothing ran, nothing was written
    let (server, cache) = shim(DirStore::new(&store), Writes::Allowed);
    expect_run("runner", runner.stage(&server.env(None)), &BTreeSet::new());
    assert_eq!((nx_entries(&store), server.served(), cache.stats().hits), (3, Served { gets: 3, puts: 0 }, 3));
    server.stop();

    // When a third site replays with a proxy set that nothing listens on and the loopback in NO_PROXY, Then it still replays
    let proxied = Site::logging("proxied", "/usr/local/runner/bin");
    let proxy = dead_proxy();
    let (server, _) = shim(DirStore::new(&store), Writes::Allowed);
    let mut env = server.env(Some("example.invalid"));
    env.extend([("HTTP_PROXY", proxy.clone()), ("http_proxy", proxy.clone())]);
    expect_run("proxied", proxied.stage(&env), &BTreeSet::new());
    assert_eq!(server.served(), Served { gets: 3, puts: 0 });
    server.stop();

    // And without the loopback in NO_PROXY the same call never reaches the shim: Nx 24 then runs every task cold instead of
    // replaying it, so the replay above is what NO_PROXY bought and the shim must be up for as long as Nx runs
    let unprotected = Site::logging("unprotected", "/usr/local/runner/bin");
    let (server, _) = shim(DirStore::new(&store), Writes::Allowed);
    let mut env: Vec<(&str, String)> = server.env(None).into_iter().filter(|(k, _)| !k.eq_ignore_ascii_case("no_proxy")).collect();
    env.extend([("HTTP_PROXY", proxy.clone()), ("http_proxy", proxy), ("NO_PROXY", "example.invalid".into()), ("no_proxy", "example.invalid".into())]);
    let (r, ran) = unprotected.stage(&env);
    assert_eq!((r.exit_code, ran.len(), server.served()), (0, 3, Served::default()), "{}\n{}", r.stdout, r.stderr);
    server.stop();

    // When the store cannot be reached, Then the run ends green and cold: every task ran, and Nx was only ever told 404 and 200
    let broken = Site::logging("broken", "/usr/local/runner/bin");
    std::fs::write(aside.path().join("plain-file"), b"x").unwrap();
    let (server, cache) = shim(DirStore::new(aside.path().join("plain-file")), Writes::Allowed);
    expect_run("broken store", broken.stage(&server.env(None)), &tasks);
    assert_eq!((server.served(), cache.degraded()), (Served { gets: 3, puts: 3 }, Some(Degraded::Unreachable)));
    server.stop();

    // When the guard allows no writes, Then the tasks run, Nx sends all three entries and none reaches the store
    let read_only = Site::logging("read-only", "/usr/local/runner/bin");
    let counting = Arc::new(Counting { inner: DirStore::new(aside.path().join("empty")), puts: AtomicU64::new(0) });
    let (server, _) = shim(counting.clone(), Writes::ReadOnly("dirty: the work tree has changes".into()));
    expect_run("read-only", read_only.stage(&server.env(None)), &tasks);
    assert_eq!((server.served(), counting.puts.load(Ordering::SeqCst), nx_entries(&aside.path().join("empty"))), (Served { gets: 3, puts: 3 }, 0, 0));
    server.stop();
}

/// A crate of the fixture with a flow test and, if given, a path dependency.
fn put_crate(ws: &Path, name: &str, dep: Option<&str>) {
    let dep = dep.map(|d| format!("\n[dependencies]\n{d} = {{ path = \"../{d}\" }}\n")).unwrap_or_default();
    put_file(ws, &format!("clis/{name}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{dep}"));
    put_file(ws, &format!("clis/{name}/src/lib.rs"), "pub fn one() -> u8 {\n    1\n}\n");
    put_file(ws, &format!("clis/{name}/tests/flow.rs"), "#[test]\nfn one() {}\n");
}

#[test]
fn a_change_two_crates_down_reruns_the_dependant_and_leaves_an_unrelated_crate_replayed() {
    // Given crates A -> B -> C (A names only B) and an unrelated D, each with a flow test, in a git checkout
    let site = Site::logging("chain", "/opt/chain/bin");
    let ws = &site.ws;
    put_file(ws, "clis/Cargo.toml", "[workspace]\nmembers = [\"fx-a\", \"fx-b\", \"fx-c\", \"fx-d\"]\nresolver = \"2\"\n");
    for (name, dep) in [("fx-a", Some("fx-b")), ("fx-b", Some("fx-c")), ("fx-c", None), ("fx-d", None)] {
        put_crate(ws, name, dep);
    }
    put_file(ws, ".gitignore", "node_modules\n.nx\n");
    write_script(&site.bin.join("cargo"), "while [ $# -gt 0 ]; do [ \"$1\" = -p ] && echo \"cargo $2\" >> \"$RAN_LOG\"; shift; done\n");
    let git = |args: &[&str]| crate::support::git_command().args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(ws).output().unwrap();
    git(&["init", "-q"]);
    let commit = |message: &str| {
        git(&["add", "-A"]);
        let done = git(&["commit", "-q", "-m", message]);
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout).trim().to_string()
    };
    let base = commit("Four crates");
    let all = ["fx-a", "fx-b", "fx-c", "fx-d"].iter().map(|c| lane_task("flow", &format!("crate-{c}:cargo-flow"), &format!("crate-{c}"))).collect();
    let pinned = lane_plan("rust-flow", &["on:rust", "run:flow"], all);
    let flows = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| format!("cargo {n}")).collect() };
    // And every crate's flow test passed once, so a second run replays them all
    let (r, did) = site.run_plan("rust-flow", &pinned, &[]);
    assert_eq!((r.exit_code, did), (0, flows(&["fx-a", "fx-b", "fx-c", "fx-d"])), "{}\n{}", r.stdout, r.stderr);
    assert_eq!(site.run_plan("rust-flow", &pinned, &[]).1, ran(&[]));

    // When a source file of C changes
    put_file(ws, "clis/fx-c/src/lib.rs", "pub fn one() -> u8 {\n    2\n}\n");
    let sha = commit("Change C");
    // Then the plan lists A, B and C and not D
    let r = site.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
    assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
    let planned: BTreeSet<String> = last_line(&r)["tasks"].as_array().unwrap().iter().filter(|task| matches!(task["kind"].as_str(), Some("flow" | "contract"))).map(|t| format!("{} {}", t["crate"].as_str().unwrap(), t["why"][0].as_str().unwrap())).collect();
    assert_eq!(planned, set(&["fx-a depends on fx-b (cargo)", "fx-b depends on fx-c (cargo)", "fx-c changed"]));
    // And the stage reruns A, B and C through the Nx cache and replays D
    let (r, did) = site.run_plan("rust-flow", &pinned, &[]);
    assert_eq!((r.exit_code, did), (0, flows(&["fx-a", "fx-b", "fx-c"])), "{}\n{}", r.stdout, r.stderr);
    assert_eq!(site.run_plan("rust-flow", &pinned, &[]).1, ran(&[]));
}

#[test]
fn the_chromium_a_browser_test_hashes_on_follows_the_pinned_playwright_not_the_installed_build() {
    // Given a checkout whose lockfile pins Playwright, and two machines that installed different Chromium builds
    let dir = tempfile::tempdir().unwrap();
    let lock = |version: &str| format!("lockfileVersion: '9.0'\n\npackages:\n\n  playwright-core@{version}:\n    resolution: {{integrity: sha512-x}}\n");
    let build = |lockfile: Option<&str>, installed: &str| {
        let (ws, browsers) = (dir.path().join(format!("ws-{installed}")), dir.path().join(format!("browsers-{installed}")));
        std::fs::create_dir_all(browsers.join(installed)).unwrap();
        std::fs::create_dir_all(&ws).unwrap();
        match lockfile {
            Some(text) => std::fs::write(ws.join("pnpm-lock.yaml"), text).unwrap(),
            None => std::fs::remove_file(ws.join("pnpm-lock.yaml")).unwrap_or(()),
        }
        let out = Command::new("node").arg("--disable-warning=MODULE_TYPELESS_PACKAGE_JSON").arg(repo_root().join("tooling/nx/chromium-build.ts")).current_dir(&ws).env("PLAYWRIGHT_BROWSERS_PATH", &browsers).env_remove("WF_CHROMIUM").output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };

    // When each machine names its Chromium, Then the two agree although the installed builds differ
    assert_eq!(build(Some(&lock("1.62.1")), "chromium-1234"), build(Some(&lock("1.62.1")), "chromium-1243"));

    // And a different pinned Playwright names a different Chromium
    assert_ne!(build(Some(&lock("1.62.1")), "chromium-1234"), build(Some(&lock("1.63.0")), "chromium-1234"));

    // And without a pinned Playwright the installed build is what counts
    assert_eq!(build(None, "chromium-1243"), "chromium-1243");
}

#[test]
fn a_task_reruns_when_a_file_its_test_reads_outside_the_project_changes_and_not_when_a_flow_run_leaves_goldens() {
    // Given the repository's real graph, and the hashes of the app's unit tests and export and the browser tests
    let w = Workspace::copy();
    let (projects, targets) = ("mla-tamagui,e2e-tamil-writing", "test:unit,export:web,e2e-browser");
    let table = w.aside.path().join("hashes.json");
    let saved = w.wf(&["test", "drift", "--projects", projects, "--targets", targets, "--save", table.to_str().unwrap()], &[]);
    assert_eq!(saved.exit_code, 0, "{}{}", saved.stdout, saved.stderr);
    let drifted_by = |w: &Workspace| -> BTreeSet<String> {
        let r = w.wf(&["test", "drift", "--projects", projects, "--targets", targets, "--against", table.to_str().unwrap()], &[]);
        let report: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap_or_else(|_| panic!("{}{}", r.stdout, r.stderr));
        report["drifted"].as_array().unwrap().iter().map(|d| d["task"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(drifted_by(&w), set(&[]), "the same tree hashes alike");

    // When the doc the app's unit test reads changes, Then that test reruns and the export does not
    w.with_edit("docs/solutions/workflow/eas-publishing.md", || assert_eq!(drifted_by(&w), set(&["mla-tamagui:test:unit"])));
    // When a flow run left golden screenshots in the app, Then no task reruns
    w.with_edit("frontend/mla-tamagui/.flow-goldens/light/snapshots/a/final.png", || assert_eq!(drifted_by(&w), set(&[])));
    // When the app's own source changes, Then the export and the tests that load it rerun
    w.with_edit("frontend/mla-tamagui/app/_layout.tsx", || {
        let changed = drifted_by(&w);
        assert!(changed.contains("mla-tamagui:export:web") && changed.contains("mla-tamagui:test:unit"), "{changed:?}");
    });
}
