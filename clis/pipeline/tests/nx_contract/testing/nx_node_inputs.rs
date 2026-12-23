use crate::nx_cache::{ran, Workspace, HARNESS};
use std::collections::BTreeSet;

#[test]
fn given_warm_node_checks_when_an_input_changes_then_only_its_consumers_rerun() {
    // Given all package checks ran and replayed once
    let w = Workspace::copy();
    let pkg = |names: &[&str], scripts: &[&str]| -> BTreeSet<String> { names.iter().flat_map(|n| scripts.iter().map(move |s| format!("{n} {s}"))).collect() };
    let checks = || w.run_node_checks(&HARNESS);
    assert_eq!(checks(), pkg(&HARNESS, &["typecheck", "lint", "test:unit"]));
    assert_eq!(checks(), ran(&[]));

    // When each input changes, Then only the expected checks run
    let typecheck_cases: Vec<(&str, &str, BTreeSet<String>)> = vec![
        ("a library everything depends on", "tooling/browser-harness/src/core/contracts.ts", pkg(&HARNESS, &["typecheck", "test:unit"]).union(&pkg(&["@tooling/browser-harness"], &["lint"])).cloned().collect()),
        ("the browser shell frame UI, whose page the browser-harness tool builds from it", "clis/harness-browser/plugins/device-frame-ui/src/adapters/App.tsx", pkg(&["@tooling/device-frame-ui"], &["typecheck", "lint", "test:unit"]).union(&pkg(&["@tooling/browser-harness"], &["typecheck", "test:unit"])).cloned().collect()),
        ("a library's own test", "tooling/browser-harness/src/core/added.test.ts", pkg(&["@tooling/browser-harness"], &["typecheck", "lint", "test:unit"])),
        ("an unrelated library", "frontend/libraries/gesture-geometry/src/index.ts", ran(&[])),
        ("a doc", "docs/plans/nx-cache/plan.md", ran(&[])),
    ];
    for (what, file, expected) in typecheck_cases {
        w.with_edit(file, || assert_eq!(checks(), expected, "{what}: {file}"));
    }
    assert_eq!(checks(), ran(&[]));
}
