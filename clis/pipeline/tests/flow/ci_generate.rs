//! `wf ci generate`: a job spec file in, the workflow YAML out.
use crate::support::{run_wf, RunOpts};

#[test]
fn a_spec_becomes_a_workflow_with_needs_from_artifacts_and_a_gate() {
    // Given a spec of a plan, a build that produces `wf` and sharded tests that consume it
    let root = tempfile::tempdir().unwrap();
    let spec = root.path().join("jobs.json");
    std::fs::write(
        &spec,
        r#"[{"id":"plan","runs_on":"ubuntu-latest","steps":[{"run":"wf ci plan"}]},
            {"id":"build","runs_on":"ubuntu-latest","steps":[{"run":"cargo build"}],"produces":["wf"]},
            {"id":"tests","runs_on":"ubuntu-latest","steps":[{"run":"wf test run"}],"consumes":["wf"],"shards":2}]"#,
    )
    .unwrap();
    let out = root.path().join("ci.yml");

    // When it is generated twice
    let argv = ["ci", "generate", "--spec", spec.to_str().unwrap(), "--out", out.to_str().unwrap()];
    let r = run_wf(&argv, &RunOpts::default().clean_env());
    let first = std::fs::read_to_string(&out).unwrap();
    run_wf(&argv, &RunOpts::default().clean_env());
    let second = std::fs::read_to_string(&out).unwrap();

    // Then the file names the dependencies from the artifact, the shard matrix and the gate, and the bytes are the same
    assert!(r.stdout.contains("\"ok\":true"), "{}", r.stdout);
    assert!(first.contains("  tests:\n    name: tests\n    needs:\n      - build\n      - plan\n"), "{first}");
    assert!(first.contains("shard:\n          - 1\n          - 2\n"), "{first}");
    assert!(first.contains("  ci-gate:\n    name: ci-gate\n    needs:\n      - plan\n      - build\n      - tests\n"), "{first}");
    assert_eq!(first, second);
}

#[test]
fn a_spec_without_plan_is_refused_with_the_reason() {
    // Given a spec with no plan job
    let root = tempfile::tempdir().unwrap();
    let spec = root.path().join("jobs.json");
    std::fs::write(&spec, r#"[{"id":"build","runs_on":"ubuntu-latest","steps":[]}]"#).unwrap();

    // When it is generated
    let r = run_wf(&["ci", "generate", "--spec", spec.to_str().unwrap()], &RunOpts::default().clean_env());

    // Then it fails naming plan
    assert!(r.stdout.contains("\"ok\":false") && r.stdout.contains("plan"), "{}", r.stdout);
}
