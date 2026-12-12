//! `wf check --hook-launcher`: a git hook runs the checkout's wf-lazy, never the `wf` on PATH; an exemption sits in a shrink-only list with a reason.
use crate::support::{run_wf, RunOpts, RunResult};
use serde_json::json;
use std::path::Path;

const KNOWN: &str = "clis/pipeline/data/hook-launcher-known.json";
const LAZY: &str = "${CARGO_TARGET_DIR:-clis/target}/debug/wf-lazy";

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn hook(root: &Path, jobs: &[(&str, &str)]) {
    let body: String = jobs.iter().map(|(name, run)| format!("    - name: {name}\n      run: {run}\n")).collect();
    put(root, "lefthook.yml", &format!("pre-commit:\n  jobs:\n{body}"));
}

fn run(root: &Path, args: &[&str]) -> RunResult {
    let mut argv = vec!["check", "--hook-launcher"];
    argv.extend_from_slice(args);
    run_wf(&argv, &RunOpts::default().cwd(root).clean_env())
}

#[test]
fn jobs_that_run_the_checkouts_wf_lazy_pass() {
    // Given jobs that call wf-lazy, mention wf only in a path, and name the crate with -p wf
    let dir = tempfile::tempdir().unwrap();
    hook(dir.path(), &[("layout", &format!("{LAZY} check --layout")), ("secrets", &format!("WF_BIN=\"$PWD/{LAZY}\" cargo test -p wf"))]);
    // When the check runs, Then it passes with nothing found
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("\"findingsTotal\":0"), "{}", r.stdout);
}

#[test]
fn a_job_that_runs_the_bare_wf_fails_naming_the_job() {
    // Given a job that calls `wf` from PATH
    let dir = tempfile::tempdir().unwrap();
    hook(dir.path(), &[("layout", &format!("{LAZY} check --layout")), ("budget", "wf check --budget")]);
    // When the check runs, Then it fails on that job only
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("job budget (line 6) runs the `wf` on PATH") && !r.stderr.contains("job layout"), "{}", r.stderr);
}

#[test]
fn a_command_v_wf_lookup_and_a_wf_after_an_and_fail() {
    // Given one job that resolves wf with command -v and one that runs wf after &&
    let dir = tempfile::tempdir().unwrap();
    hook(dir.path(), &[("oracle", "WF_BIN=\"$(command -v wf)\" cargo test"), ("chain", "cargo build && wf check --staged")]);
    // When the check runs, Then both are named
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("job oracle") && r.stderr.contains("job chain"), "{}", r.stderr);
}

#[test]
fn a_script_under_lefthook_dir_is_scanned_too() {
    // Given a git-hook script that calls wf
    let dir = tempfile::tempdir().unwrap();
    hook(dir.path(), &[]);
    put(dir.path(), ".lefthook/pre-rebase/guard.sh", "#!/bin/sh\nwf check --budget\n");
    // When the check runs, Then the script is named
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains(".lefthook/pre-rebase/guard.sh"), "{}", r.stderr);
}

#[test]
fn a_recorded_exemption_with_a_reason_passes_and_goes_stale_when_the_job_is_fixed() {
    // Given the bare wf in a job that the known list records with a reason
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    hook(root, &[("rust-clis", "WF_BIN=\"$(command -v wf)\" cargo test")]);
    put(root, KNOWN, &json!({ "known": [{ "key": "hook-launcher|lefthook.yml|rust-clis", "reason": "parity oracle" }] }).to_string());
    // When the check runs, Then it passes and counts it as known
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("\"known\":1"), "{}", r.stdout);
    // And once the job uses wf-lazy, the stale entry fails
    hook(root, &[("rust-clis", &format!("WF_BIN={LAZY} cargo test"))]);
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("no longer occurs"), "{}", r.stderr);
}

#[test]
fn an_exemption_without_a_reason_fails() {
    // Given a recorded exemption whose reason is empty
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    hook(root, &[("rust-clis", "wf test")]);
    put(root, KNOWN, &json!({ "known": [{ "key": "hook-launcher|lefthook.yml|rust-clis", "reason": "" }] }).to_string());
    // When the check runs, Then it fails
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("has no reason"), "{}", r.stderr);
}
