use crate::cli_e2e_fixture::{declare_rca_e2e_modules, RCA_GROUPS};
use crate::nx_cache::{last_line, set, Workspace};
use std::collections::BTreeSet;

#[test]
fn a_crate_with_e2e_groups_plans_one_entry_per_group_for_a_change_of_its_own_and_none_for_one_of_a_dependency() {
    // Given this repository's files as a git checkout
    let w = Workspace::copy();
    declare_rca_e2e_modules(&w);
    let git = |args: &[&str]| crate::support::git_command().args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(w.dir.path()).output().unwrap();
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    assert!(git(&["commit", "-q", "-m", "The copy"]).status.success());
    // And the e2e entries of the rca crate a commit that changes `file` would plan, by group and Nx target
    let planned = |file: &str| -> BTreeSet<String> {
        let mut entries = BTreeSet::new();
        let base = String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]).stdout).trim().to_string();
        w.with_edit(file, || {
            assert!(git(&["add", file]).status.success());
            let sha = w.commit("Change one file");
            let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
            assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
            entries = last_line(&r)["tasks"].as_array().unwrap().iter().filter(|task| matches!(task["kind"].as_str(), Some("e2e" | "e2e-smoke")) && task["crate"] == "rca").map(|t| format!("{} {}", t["group"].as_str().unwrap_or("-"), t["target"].as_str().unwrap_or("-"))).collect();
        });
        entries
    };

    // When a file of the crate changes, Then every group is an entry of its own, run as its own Nx task
    let every: BTreeSet<String> = RCA_GROUPS.iter().map(|g| format!("{g} cargo-e2e-{g}")).collect();
    assert_eq!(planned("clis/rca/src/infrastructure/worker_run.rs"), every);
    // When only a dependency changes, Then the same smoke target runs and the live comparison is left out
    assert_eq!(planned("clis/wf-kit/src/infrastructure/args.rs"), set(&["alpha cargo-e2e-alpha"]));
}
