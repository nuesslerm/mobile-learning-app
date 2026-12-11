//! `wf check --unbounded`: a call with no deadline fails, unless recorded in the shrink-only known file.
use crate::support::{run_wf, RunOpts, RunResult};
use std::path::Path;
use std::process::Command;

const KNOWN: &str = "clis/pipeline/data/unbounded-known.json";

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
    let mut argv = vec!["check", "--unbounded"];
    argv.extend_from_slice(args);
    run_wf(&argv, &RunOpts::default().cwd(root).clean_env())
}

#[test]
fn calls_that_name_a_deadline_pass() {
    // Given a client with a timeout, a curl with --max-time, a fetch with a signal and a child waited on through the helper
    let dir = repo();
    put(dir.path(), "clis/a/src/lib.rs", "fn f() { let c = reqwest::Client::builder().timeout(T).build(); }\n");
    put(dir.path(), "clis/b/src/lib.rs", "fn g() { let mut c = Command::new(\"x\").spawn().unwrap(); waits::wait_until(\"x ends\", D, || c.try_wait().ok().flatten()); let _ = c.wait(); }\n");
    put(dir.path(), "tooling/x/run.ts", "await fetch(u, { signal: AbortSignal.timeout(5000) });\n");
    put(dir.path(), ".github/workflows/ci.yml", "      - run: curl -fsS --max-time 20 https://example.test\n");
    // When the check runs
    let r = run(dir.path(), &[]);
    // Then it passes with nothing found
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("\"findingsTotal\":0"), "{}", r.stdout);
}

#[test]
fn a_call_with_no_deadline_fails_naming_the_file_line_and_fix() {
    // Given a bare client, a child waited on with no deadline, a bare fetch and a bare curl
    let dir = repo();
    put(dir.path(), "clis/a/src/lib.rs", "fn f() {\n    let c = reqwest::Client::new();\n}\n");
    put(dir.path(), "clis/b/src/lib.rs", "fn g() {\n    let out = Command::new(\"x\").output();\n}\n");
    put(dir.path(), "tooling/x/run.ts", "const r = await fetch(url);\n");
    put(dir.path(), ".github/workflows/ci.yml", "      - run: |\n          curl -fsS https://example.test\n");
    // When the check runs
    let r = run(dir.path(), &[]);
    // Then it fails, naming each site with its line and how to fix it
    assert_eq!(r.exit_code, 1, "{}", r.stdout);
    for site in ["clis/a/src/lib.rs:2", "clis/b/src/lib.rs:2", "tooling/x/run.ts:1", ".github/workflows/ci.yml:2"] {
        assert!(r.stderr.contains(site), "{site} missing from {}", r.stderr);
    }
    assert!(r.stderr.contains("--max-time"), "{}", r.stderr);
}

#[test]
fn a_recorded_site_passes_and_a_new_one_fails() {
    // Given one recorded bare curl in a workflow
    let dir = repo();
    put(dir.path(), ".github/workflows/ci.yml", "      - run: curl -fsS https://a.test\n");
    assert_eq!(run(dir.path(), &["--write-known"]).exit_code, 0);
    assert!(dir.path().join(KNOWN).is_file());
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-qm", "base"]);
    assert_eq!(run(dir.path(), &[]).exit_code, 0);
    // When a second bare curl is added
    put(dir.path(), ".github/workflows/ci.yml", "      - run: curl -fsS https://a.test\n      - run: curl -fsS https://b.test\n");
    let r = run(dir.path(), &[]);
    // Then only the new site fails
    assert_eq!(r.exit_code, 1, "{}", r.stdout);
    assert!(r.stderr.contains("ci.yml:2"), "{}", r.stderr);
}
