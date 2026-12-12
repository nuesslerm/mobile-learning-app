//! `wf ci graph`: a caller's workflow expanded into the jobs of the reusable workflow it calls, with the jobs its inputs switch off dropped.
use crate::support::{run_wf, RunOpts};
use std::path::Path;

fn put(dir: &Path, name: &str, body: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(name), body).unwrap();
}

fn workflows() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join(".github/workflows");
    put(
        &dir,
        "ci-hosted-core.yml",
        "name: core\non: { push: { branches: [dev] } }\njobs:\n  trigger:\n    runs-on: ubuntu-latest\n    steps: [{ run: a }]\n  run:\n    needs: trigger\n    uses: ./.github/workflows/pipeline.yml\n    with:\n      stages: core\n  dashboard:\n    needs: run\n    runs-on: ubuntu-latest\n    steps: [{ run: a }, { run: b }]\n",
    );
    put(
        &dir,
        "pipeline.yml",
        "name: pipeline\non:\n  workflow_call:\n    inputs:\n      stages: { type: string, default: all }\njobs:\n  plan:\n    runs-on: ubuntu-latest\n    steps: [{ run: a }]\n  core-tests:\n    needs: plan\n    if: ${{ inputs.stages == 'all' || inputs.stages == 'core' }}\n    strategy: { matrix: { shard: [1, 2] } }\n    runs-on: ubuntu-latest\n    steps: [{ run: a }, { run: b }]\n  deploy:\n    needs: plan\n    if: ${{ inputs.stages == 'all' || inputs.stages == 'deploy' }}\n    runs-on: ubuntu-latest\n    steps: [{ run: a }]\n  report:\n    needs: [core-tests, deploy]\n    if: ${{ !cancelled() }}\n    runs-on: ubuntu-latest\n    steps: [{ run: a }]\n",
    );
    root
}

fn graph(root: &Path, extra: &[&str]) -> serde_json::Value {
    let dir = root.join(".github/workflows");
    let mut argv = vec!["ci", "graph", "--dir", dir.to_str().unwrap()];
    argv.extend_from_slice(extra);
    let r = run_wf(&argv, &RunOpts::default().clean_env());
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    serde_json::from_str(r.stdout.lines().last().unwrap()).unwrap()
}

fn ids(g: &serde_json::Value) -> Vec<String> {
    g["graphs"][0]["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_called_workflow_is_expanded_and_the_jobs_its_inputs_switch_off_are_dropped() {
    // Given a hosted workflow that calls a shared pipeline with `stages: core`
    let root = workflows();

    // When its graph is read
    let g = graph(root.path(), &["ci-hosted-core.yml"]);

    // Then the pipeline's jobs appear under the caller's name, the deploy job is gone, and the report joins the tests
    let mut names = ids(&g);
    names.sort();
    assert_eq!(names, ["dashboard", "run / core-tests", "run / plan", "run / report", "trigger"]);
    let edges = g["graphs"][0]["edges"].to_string();
    assert!(edges.contains(r#"["run / plan","run / core-tests"]"#), "{edges}");
    assert!(edges.contains(r#"["run / core-tests","run / report"]"#), "{edges}");
    assert!(edges.contains(r#"["trigger","run / plan"]"#), "{edges}");
    assert!(edges.contains(r#"["run / report","dashboard"]"#), "{edges}");
    assert!(!edges.contains("deploy"), "{edges}");
}

#[test]
fn the_metrics_count_jobs_steps_matrix_jobs_and_the_longest_chain() {
    // Given the same workflow
    let root = workflows();

    // When the metrics are read
    let m = graph(root.path(), &["ci-hosted-core.yml"])["graphs"][0]["metrics"].clone();

    // Then they hold the pruned graph: 5 jobs, 7 steps, 1 matrix job, a chain of 5
    assert_eq!((m["jobs"].as_u64(), m["steps"].as_u64(), m["matrix_jobs"].as_u64(), m["depth"].as_u64()), (Some(5), Some(7), Some(1), Some(5)));
    assert_eq!(m["critical_path"][0], "trigger");
}

#[test]
fn keeping_inactive_jobs_shows_the_whole_shared_pipeline() {
    // Given the same workflow
    let root = workflows();

    // When it is read with --keep-inactive
    let g = graph(root.path(), &["ci-hosted-core.yml", "--keep-inactive"]);

    // Then the deploy job is there, marked as not active
    let deploy = g["graphs"][0]["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "run / deploy").unwrap().clone();
    assert_eq!(deploy["active"], "no");
}

#[test]
fn two_saved_graphs_are_compared_by_their_totals_and_per_workflow() {
    // Given the pruned graph and the whole one saved to files
    let root = workflows();
    let dir = root.path().join(".github/workflows");
    let save = |name: &str, extra: &[&str]| {
        let mut argv = vec!["ci", "graph", "--dir", dir.to_str().unwrap(), "ci-hosted-core.yml"];
        argv.extend_from_slice(extra);
        let r = run_wf(&argv, &RunOpts::default().clean_env());
        let path = root.path().join(name);
        std::fs::write(&path, r.stdout).unwrap();
        path
    };
    let before = save("before.json", &["--keep-inactive"]);
    let after = save("after.json", &[]);

    // When they are compared
    let r = run_wf(&["ci", "graph", "--diff", before.to_str().unwrap(), after.to_str().unwrap()], &RunOpts::default().clean_env());
    let out: serde_json::Value = serde_json::from_str(r.stdout.lines().last().unwrap()).unwrap();

    // Then the pruned graph is one job and one step smaller
    assert_eq!((out["delta"]["jobs"].as_i64(), out["delta"]["steps"].as_i64()), (Some(-1), Some(-1)));
    assert_eq!(out["workflows"][0]["workflow"], "ci-hosted-core.yml");
}

#[test]
fn the_html_page_draws_every_job_of_the_workflow() {
    // Given the workflows
    let root = workflows();
    let dir = root.path().join(".github/workflows");

    // When the graph is rendered as html
    let r = run_wf(&["ci", "graph", "--dir", dir.to_str().unwrap(), "ci-hosted-core.yml", "--format", "html"], &RunOpts::default().clean_env());

    // Then the page holds one drawing with a box per job
    assert!(r.stdout.contains("<svg") && r.stdout.contains("run / core-tests") && r.stdout.contains("matrix"), "{}", r.stdout);
    assert_eq!(r.stdout.matches("<rect").count(), 5);
}

#[test]
fn two_workflows_merge_side_by_side_and_a_shared_job_is_kept_once() {
    // Given two hosted workflows that call the same pipeline
    let root = workflows();
    let dir = root.path().join(".github/workflows");
    std::fs::copy(dir.join("ci-hosted-core.yml"), dir.join("ci-hosted-other.yml")).unwrap();
    let jobs = |extra: &[&str]| {
        let mut argv = vec!["ci", "graph", "--dir", dir.to_str().unwrap(), "ci-hosted-core.yml", "ci-hosted-other.yml", "--merge"];
        argv.extend_from_slice(extra);
        let r = run_wf(&argv, &RunOpts::default().clean_env());
        serde_json::from_str::<serde_json::Value>(r.stdout.lines().last().unwrap()).unwrap()["graphs"][0]["metrics"]["jobs"].as_u64()
    };

    // When they are merged without and with the plan job shared
    let (apart, shared) = (jobs(&[]), jobs(&["--share", "plan"]));

    // Then side by side holds both copies and sharing keeps one plan
    assert_eq!((apart, shared), (Some(10), Some(9)));
}

#[test]
fn the_simulation_runs_a_chain_by_the_table_and_a_matrix_job_takes_its_shards_of_runner_time() {
    // Given the pruned graph and a cost table: a chain of five jobs, the tests in 2 shards
    let root = workflows();
    let dir = root.path().join(".github/workflows");
    let table = root.path().join("costs.json");
    std::fs::write(
        &table,
        r#"{"default_s":0,"workflows":{"core":{"trigger":{"p50_s":1,"shards":1},"plan":{"p50_s":10,"shards":1},"core-tests":{"p50_s":100,"shards":2},"report":{"p50_s":5,"shards":1},"dashboard":{"p50_s":4,"shards":1}}}}"#,
    )
    .unwrap();

    // When it is simulated
    let r = run_wf(&["ci", "graph", "--dir", dir.to_str().unwrap(), "ci-hosted-core.yml", "--simulate", "--costs", table.to_str().unwrap()], &RunOpts::default().clean_env());
    let s = serde_json::from_str::<serde_json::Value>(r.stdout.lines().last().unwrap()).unwrap()["graphs"][0]["metrics"]["simulation"].clone();

    // Then the run takes the sum of the chain, and the runner time counts both shards
    assert_eq!((s["makespan_s"].as_f64(), s["critical_path_s"].as_f64(), s["runner_s"].as_f64()), (Some(120.0), Some(120.0), Some(220.0)));
    assert_eq!(s["uncosted"].as_array().unwrap().len(), 0);
}
