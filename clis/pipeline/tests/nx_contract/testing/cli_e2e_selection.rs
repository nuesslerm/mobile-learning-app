use crate::nx_cache::{last_line, Workspace};

#[test]
fn a_crate_with_an_e2e_binary_has_distinct_e2e_and_flow_tasks() {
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
        // Then the plan selects both binaries as separate tasks for the crate.
        let count = |kind: &str| plan["tasks"].as_array().unwrap().iter().filter(|task| task["kind"] == kind && task["crate"] == "wf-bench").count();
        assert_eq!((count("e2e"), count("flow"), count("e2e-smoke")), (1, 1, 0), "{plan}");
    });
}
