use crate::nx_cache::{last_line, ran, set, write_script, Workspace};
use crate::support::lane_task;
use std::collections::BTreeSet;

const RCA_GROUPS: [&str; 2] = ["alpha", "compare_beta"];

fn declare_rca_e2e_modules(w: &Workspace) {
    let manifest = w.path("clis/rca/Cargo.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let declared = "[package.metadata.e2e]\nuses = [\"rca-service\"]\n\n";
    std::fs::write(&manifest, text.replace("[package.metadata.arch]", &format!("{declared}[package.metadata.arch]"))).unwrap();
    for (file, body) in [
        ("e2e.rs", "#[path = \"e2e_support/shared.rs\"]\nmod shared;\n#[path = \"e2e_units/testing/alpha.rs\"]\nmod alpha;\n#[path = \"e2e_units/testing/compare_beta.rs\"]\nmod compare_beta;\n"),
        ("e2e_support/shared.rs", "\n"),
        ("e2e_units/testing/alpha.rs", "#[test]\nfn given_a_request_when_sent_then_it_answers() {}\n"),
        ("e2e_units/testing/compare_beta.rs", "#[test]\nfn given_a_live_model_when_compared_then_scores_are_recorded() {}\n"),
    ] {
        let path = w.path(&format!("clis/rca/tests/{file}"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
}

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

#[test]
fn nx_reruns_an_e2e_group_exactly_when_its_test_file_or_what_every_group_reads_changed() {
    let w = Workspace::copy();
    declare_rca_e2e_modules(&w);
    // the double logs the crate and the test filter each task was asked for
    write_script(&w.bin.join("cargo"), "if [ \"$1\" = metadata ]; then echo 'the Nx graph must not need cargo' >&2; exit 1; fi\nwhile [ $# -gt 0 ]; do [ \"$1\" = -p ] && p=\"$2\"; last=\"$1\"; shift; done\necho \"cargo $p $last\" >> \"$RAN_LOG\"\n");
    let entries = RCA_GROUPS.iter().map(|g| lane_task("e2e", &format!("crate-rca:cargo-e2e-{g}"), &format!("crate-rca/{g}"))).collect();
    let plan = w.plan("cli-e2e", &["run:cli-e2e"], entries);
    let groups = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|g| format!("cargo rca {g}::")).collect() };
    let every = groups(&RCA_GROUPS);

    // Given every group passed once
    let (r, did) = w.run_lane("cli-e2e", &plan, &[]);
    assert_eq!((r.exit_code, did), (0, every.clone()), "{}\n{}", r.stdout, r.stderr);
    // Then nothing changed means nothing runs
    assert_eq!(w.run_lane("cli-e2e", &plan, &[]).1, ran(&[]));

    // When a file changes, Then exactly the groups that read it run again
    let cases: Vec<(&str, &str, BTreeSet<String>)> = vec![
        ("the test file of one group", "clis/rca/tests/e2e_units/testing/alpha.rs", groups(&["alpha"])),
        ("the test file of another group", "clis/rca/tests/e2e_units/testing/compare_beta.rs", groups(&["compare_beta"])),
        ("the helpers every group imports", "clis/rca/tests/e2e_support/shared.rs", every.clone()),
        ("the module list of the suite", "clis/rca/tests/e2e.rs", every.clone()),
        ("the support the suite shares with the flow tests", "clis/rca/tests/flow/support/mod.rs", every.clone()),
        ("the source the asks go through", "clis/rca/src/infrastructure/dispatch_run.rs", every.clone()),
        ("the rca client every ask calls", "clis/rca/src/infrastructure/rca_client.rs", every.clone()),
        ("the worker that Cargo builds into the crate", "clis/rca/src/infrastructure/worker_run.rs", every.clone()),
        ("a flow test of the crate", "clis/rca/tests/flow/ask.rs", ran(&[])),
        ("the lockfile", "clis/Cargo.lock", every.clone()),
        ("a crate it builds on", "clis/wf-kit/src/infrastructure/args.rs", every.clone()),
        ("a doc", "docs/plans/nx-cache/plan.md", ran(&[])),
    ];
    for (what, file, expected) in cases {
        w.with_edit(file, || assert_eq!(w.run_lane("cli-e2e", &plan, &[]).1, expected, "{what}: {file}"));
    }
    // And once each file is back, everything is replayed again
    assert_eq!(w.run_lane("cli-e2e", &plan, &[]).1, ran(&[]));
}
