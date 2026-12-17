use crate::nx_cache::{flow_plan, set, Workspace, ANDROID, BROWSER, CRATES, SERVICES};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) struct FlowEdit {
    pub scenario: &'static str,
    pub path: &'static str,
    pub expected: BTreeSet<String>,
}

pub(crate) fn flow_runs(services: &[&str], crates: &[&str]) -> BTreeSet<String> {
    services.iter().map(|name| format!("{name} test:flow"))
        .chain(crates.iter().map(|name| format!("cargo {name}")))
        .collect()
}

pub(crate) fn warm_flow_plan() -> (Workspace, PathBuf) {
    let workspace = Workspace::copy();
    let plan = flow_plan(&workspace);
    expect_flow_runs(&workspace, &plan, &flow_runs(&SERVICES, &CRATES), "initial flow run");
    (workspace, plan)
}

pub(crate) fn expect_flow_runs(workspace: &Workspace, plan: &Path, expected: &BTreeSet<String>, scenario: &str) {
    let (result, actual) = workspace.run_lane("flow", plan, &[]);
    assert_eq!(result.exit_code, 0, "{scenario}\n{}\n{}", result.stdout, result.stderr);
    assert_eq!(&actual, expected, "{scenario}");
}

pub(crate) fn check_flow_edits(edits: &[FlowEdit]) {
    let (workspace, plan) = warm_flow_plan();
    for edit in edits {
        assert!(workspace.path(edit.path).is_file(), "missing flow input: {}", edit.path);
        workspace.with_edit(edit.path, || {
            let scenario = format!("{}: {}", edit.scenario, edit.path);
            expect_flow_runs(&workspace, &plan, &edit.expected, &scenario);
        });
    }
}

pub(crate) fn warm_e2e_harnesses() -> Workspace {
    let w = Workspace::copy();

    // Given every focused test passed once on each harness
    for platform in ["browser", "android"] {
        let plan = w.e2e_plan(platform);
        let (r, did) = w.run_lane(platform, &plan, &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        let all: &[&str] = if platform == "browser" { &BROWSER } else { &ANDROID };
        assert_eq!(did, all.iter().map(|t| format!("e2e {platform} {t}")).collect(), "the first run runs every test");
    }
    // Then nothing changed means nothing runs
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])));
    w
}

pub(crate) struct E2eEdit {
    pub scenario: &'static str,
    pub path: &'static str,
    pub browser: &'static [&'static str],
    pub android: &'static [&'static str],
}

pub(crate) fn check_e2e_edits(edits: &[E2eEdit]) {
    // Given both harnesses have cached results
    let w = warm_e2e_harnesses();
    for edit in edits {
        // When one file changes, Then exactly the tests that read it run on each harness
        w.with_edit(edit.path, || {
            assert_eq!(
                (w.would_run("browser"), w.would_run("android")),
                (set(edit.browser), set(edit.android)),
                "{}: {}", edit.scenario, edit.path,
            );
        });
    }
}
