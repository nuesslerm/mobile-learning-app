use crate::nx_cache::Workspace;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn release_hashes(workspace: &Workspace, projects: &str) -> BTreeMap<String, String> {
    let output = workspace.aside.path().join("release-hashes.json");
    let command = [
        "test",
        "drift",
        "--projects",
        projects,
        "--targets",
        "cargo-build-release",
        "--save",
        output.to_str().unwrap(),
    ];
    let result = workspace.wf(&command, &[]);
    assert_eq!(result.exit_code, 0, "{}\n{}", result.stdout, result.stderr);
    let report: Value = serde_json::from_slice(&std::fs::read(output).unwrap()).unwrap();
    report["tasks"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(task, value)| (task.clone(), value["hash"].as_str().unwrap().to_string()))
        .collect()
}

#[test]
fn given_release_builds_when_dependencies_change_then_only_production_edits_move_the_key() {
    let workspace = Workspace::copy();
    let dispatch: BTreeMap<String, String> = serde_json::from_slice(
        &std::fs::read(workspace.path("clis/wf/src/infrastructure/external-binaries.json"))
            .unwrap(),
    )
    .unwrap();
    let projects: BTreeSet<_> = dispatch
        .into_values()
        .chain(["wf".to_string()])
        .map(|name| format!("crate-{name}"))
        .collect();
    let selected = projects
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(",");
    let hashes = || release_hashes(&workspace, &selected);
    let baseline = hashes();
    let expected = projects
        .iter()
        .map(|name| format!("{name}:cargo-build-release"))
        .collect::<BTreeSet<_>>();
    assert_eq!(baseline.keys().cloned().collect::<BTreeSet<_>>(), expected);

    let registry = workspace.path("clis/pipeline/tests/nx_contract/testing/nx_flow_registry.rs");
    let saved = workspace.aside.path().join("nx_flow_registry.rs");
    std::fs::rename(&registry, &saved).unwrap();
    workspace.with_replace(
        "clis/pipeline/tests/nx_contract.rs",
        "#[path = \"nx_contract/testing/nx_flow_registry.rs\"]\nmod nx_flow_registry;\n",
        "",
        || assert_eq!(hashes(), baseline, "pipeline test inventory"),
    );
    std::fs::rename(saved, registry).unwrap();

    workspace.with_edit(
        "clis/harness-browser/plugins/device-frame-ui/src/index.ts",
        || {
            assert_eq!(hashes(), baseline, "nested TypeScript project source");
        },
    );
    workspace.with_edit("clis/harness-browser/src/infrastructure/browser.rs", || {
        let changed = hashes();
        assert_eq!(
            changed.keys().collect::<Vec<_>>(),
            baseline.keys().collect::<Vec<_>>()
        );
        let different: Vec<_> = changed
            .iter()
            .filter(|(task, hash)| baseline[*task] != **hash)
            .map(|(task, _)| task.as_str())
            .collect();
        assert_eq!(different, ["crate-wf:cargo-build-release"]);
    });
}
