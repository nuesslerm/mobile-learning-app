//! `wf check --waits`: a sleep, a timer promise or a literal test timeout outside the helpers fails, unless recorded in the shrink-only known file.
use crate::support::{run_wf, RunOpts, RunResult};
use std::path::Path;
use std::process::Command;

const KNOWN: &str = "clis/pipeline/data/waits-known.json";

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    let ok = Command::new("git").args(args).current_dir(root).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    dir
}

fn run(root: &Path, args: &[&str]) -> RunResult {
    let mut argv = vec!["check", "--waits"];
    argv.extend_from_slice(args);
    run_wf(&argv, &RunOpts::default().cwd(root).clean_env())
}

#[test]
fn event_waits_and_the_helpers_own_timers_pass() {
    // Given code that waits through the helpers, a helper that sleeps inside, and a product timer outside any test
    let dir = repo();
    put(dir.path(), "clis/a/src/lib.rs", "fn f() { waits::wait_until(\"port open\", DEADLINE, || probe()); }\n");
    put(dir.path(), "libraries/waits/rust/src/infrastructure/waits.rs", "fn poll() { std::thread::sleep(step); }\n");
    put(dir.path(), "frontend/app/dock.ts", "const id = setTimeout(celebrate, CELEBRATE_MS);\n");
    // When the check runs
    let r = run(dir.path(), &[]);
    // Then it passes with nothing found
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("\"findingsTotal\":0"), "{}", r.stdout);
}

#[test]
fn a_bare_sleep_in_each_language_fails_naming_the_file_and_line() {
    // Given a Rust sleep, a TS timer promise, a literal test timeout, a Lua pause and a CI sleep
    let dir = repo();
    put(dir.path(), "clis/a/src/lib.rs", "fn f() {\n    std::thread::sleep(Duration::from_millis(50));\n}\n");
    put(dir.path(), "tooling/x/src/run.ts", "await new Promise((r) => setTimeout(r, 250));\n");
    put(dir.path(), "frontend/x/src/a.test.ts", "it('loads', async () => {\n  await load();\n}, 20_000);\n");
    put(dir.path(), "e2e/flow.lua", "os.execute(\"sleep 2\")\n");
    put(dir.path(), ".github/workflows/ci.yml", "      - run: |\n          sleep 5\n");
    // When the check runs
    let r = run(dir.path(), &[]);
    // Then it fails, naming each site with its line
    assert_eq!(r.exit_code, 1, "{}", r.stdout);
    for site in ["clis/a/src/lib.rs:2", "tooling/x/src/run.ts:1", "frontend/x/src/a.test.ts:3", "e2e/flow.lua:1", ".github/workflows/ci.yml:2"] {
        assert!(r.stderr.contains(site), "{site} missing from {}", r.stderr);
    }
}

#[test]
fn a_recorded_site_passes_and_one_more_in_the_same_file_fails() {
    // Given a file with one sleep recorded in the known file and committed
    let dir = repo();
    put(dir.path(), "clis/a/src/lib.rs", "fn f() { std::thread::sleep(d); }\n");
    let wrote = run(dir.path(), &["--write-known"]);
    assert_eq!(wrote.exit_code, 0, "{}", wrote.stderr);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-qm", "known"]);
    // When a second sleep is added to the same file
    put(dir.path(), "clis/a/src/lib.rs", "fn f() { std::thread::sleep(d); }\nfn g() { std::thread::sleep(d); }\n");
    let r = run(dir.path(), &[]);
    // Then only the new one fails
    assert_eq!(r.exit_code, 1, "{}", r.stdout);
    assert!(r.stderr.contains("clis/a/src/lib.rs:2"), "{}", r.stderr);
    assert!(!r.stderr.contains("clis/a/src/lib.rs:1"), "{}", r.stderr);
    assert!(std::fs::read_to_string(dir.path().join(KNOWN)).unwrap().contains("clis/a/src/lib.rs|sleep#1"));
}

#[test]
fn a_vitest_config_must_turn_off_the_wall_clock_timeouts_and_a_minified_bundle_is_not_read() {
    // Given a vitest config that keeps vitest's timeouts, one that turns them off, and a generated bundle holding a timer promise on one long line
    let dir = repo();
    put(dir.path(), "frontend/a/vitest.config.ts", "export default defineConfig({ test: { environment: 'node' } });\n");
    put(dir.path(), "frontend/b/vitest.config.ts", "export default defineConfig({ test: { testTimeout: 0, hookTimeout: 0 } });\n");
    put(dir.path(), "frontend/c/src/bundle.ts", &format!("export const JS = \"{}new Promise((r) => setTimeout(r, 5))\";\n", "x".repeat(1200)));
    // When the check runs
    let r = run(dir.path(), &[]);
    // Then only the config that keeps the timeouts fails
    assert_eq!(r.exit_code, 1, "{}", r.stdout);
    assert!(r.stderr.contains("frontend/a/vitest.config.ts: a vitest config without `testTimeout: 0, hookTimeout: 0`"), "{}", r.stderr);
    assert!(!r.stderr.contains("frontend/b/"), "{}", r.stderr);
    assert!(!r.stderr.contains("bundle.ts"), "{}", r.stderr);
}
