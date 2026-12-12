//! `wf check --ci-graph`: a compiled area equals its spec, passes actionlint and keeps its critical path inside the budget.
use crate::support::{run_wf, RunOpts, RunResult};
use std::path::Path;
use std::process::Command;

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn repo(budget_s: u64) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    assert!(Command::new("git").args(["init", "-q"]).current_dir(dir.path()).status().unwrap().success());
    put(
        dir.path(),
        "clis/pipeline/data/ci-graph-areas.json",
        &format!(
            r#"{{"setup_s":30,"cap":20,"areas":[{{"name":"core","file":".github/workflows/core.yml","budget_s":{budget_s},"jobs":[
                {{"id":"plan","runs_on":"ubuntu-latest","steps":[{{"run":"wf ci plan"}}],"cost_key":"core/plan"}},
                {{"id":"build","runs_on":"ubuntu-latest","steps":[{{"run":"cargo build"}}],"produces":["wf"],"cost_key":"core/build"}},
                {{"id":"tests","runs_on":"ubuntu-latest","steps":[{{"run":"wf test run"}}],"consumes":["wf"],"cost_key":"core/tests"}}]}}]}}"#
        ),
    );
    put(dir.path(), "clis/pipeline/data/ci-graph-costs.json", r#"{"jobs":{"core/plan":{"expected_s":40},"core/build":{"expected_s":90},"core/tests":{"expected_s":150}}}"#);
    let bin = dir.path().join("bin");
    put(&bin, "actionlint", "#!/bin/sh\nexit 0\n");
    Command::new("chmod").args(["+x", bin.join("actionlint").to_str().unwrap()]).status().unwrap();
    dir
}

fn run(root: &Path, args: &[&str]) -> RunResult {
    let mut argv = vec!["check", "--ci-graph"];
    argv.extend_from_slice(args);
    run_wf(&argv, &RunOpts::default().cwd(root).bin_dir(&root.join("bin")).clean_env())
}

#[test]
fn a_regenerated_area_that_matches_its_file_and_budget_passes() {
    // Given an area whose workflow file was written from its spec, with a budget above its critical path of 40 + 90 + 150 s
    let dir = repo(400);
    assert_eq!(run(dir.path(), &["--write"]).exit_code, 0);

    // When the check runs
    let r = run(dir.path(), &[]);

    // Then it passes and reports the simulated critical path
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains("\"critical_path_s\":280"), "{}", r.stdout);
}

#[test]
fn a_hand_edited_workflow_file_is_a_drift_finding() {
    // Given a generated file that someone edited
    let dir = repo(400);
    run(dir.path(), &["--write"]);
    let file = dir.path().join(".github/workflows/core.yml");
    std::fs::write(&file, std::fs::read_to_string(&file).unwrap() + "# hand edit\n").unwrap();

    // When the check runs
    let r = run(dir.path(), &[]);

    // Then it fails and names the file
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("core.yml differs from its spec"), "{}", r.stderr);
}

#[test]
fn a_critical_path_over_the_budget_fails() {
    // Given the same area with a budget of 200 s
    let dir = repo(200);
    run(dir.path(), &["--write"]);

    // When the check runs
    let r = run(dir.path(), &[]);

    // Then it fails with the simulated seconds and the budget
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("280 s, over its budget of 200 s"), "{}", r.stderr);
}
