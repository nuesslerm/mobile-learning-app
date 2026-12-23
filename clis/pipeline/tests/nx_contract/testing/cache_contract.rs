//! The cache layers' contract (docs/solutions/ci/cache-layers.md): a cached Nx target that writes files names them in `outputs`, so
//! the bucket holds what the task produced and a clean runner restores it. A target that only passes or fails (a verdict) lists none.
use crate::support::repo_root;
use serde_json::Value;
use std::collections::BTreeSet;
use std::process::Command;

/// The cached targets whose run writes files a replay must put back.
const FILE_WRITING: &[&str] = &["typecheck", "export:web", "export:eas"];

/// The cached targets that produce a verdict and nothing else.
fn is_verdict_only(name: &str) -> bool {
    name == "lint" || name.starts_with("test:") || name.starts_with("check:") || name.starts_with("cargo-")
}

fn target_defaults() -> serde_json::Map<String, Value> {
    let text = std::fs::read_to_string(repo_root().join("nx.json")).expect("nx.json is readable");
    let nx: Value = serde_json::from_str(&text).expect("nx.json is JSON");
    nx["targetDefaults"].as_object().cloned().expect("nx.json has targetDefaults")
}

fn outputs_of(target: &Value) -> usize {
    target["outputs"].as_array().map_or(0, Vec::len)
}

#[test]
fn each_rca_executable_is_a_separate_cached_input_to_integration_tests() {
    // Given the actual Nx graph of the integration suites.
    let root = repo_root();
    let result = Command::new(root.join("node_modules/.bin/nx")).args(["graph", "--print"]).current_dir(root).env("NX_DAEMON", "false").output().unwrap();
    assert!(result.status.success() && result.stderr.is_empty(), "{}", String::from_utf8_lossy(&result.stderr));
    let graph: Value = serde_json::from_slice(&result.stdout).unwrap();
    let nodes = &graph["graph"]["nodes"];
    let bins = ["rca-service", "rca-exec"];

    // When Nx builds the prerequisites, Then each crate owns one executable output for the host.
    for bin in bins {
        let build = &nodes[format!("crate-{bin}")]["data"]["targets"]["cargo-build-native"];
        assert_eq!(build["cache"], true);
        assert_eq!(build["outputs"], serde_json::json!([format!("{{workspaceRoot}}/.agents/tmp/rca-bins/{bin}")]));
        assert!(build["inputs"].as_array().unwrap().iter().any(|entry| entry == "platform"));
    }

    // The test task depends on both exact providers and hashes the executables it runs.
    let provides = bins.map(|bin| format!("crate-{bin}:cargo-build-native"));
    for krate in ["crate-t3-serve", "crate-orca-serve", "crate-conductor-serve"] {
        let test = &nodes[krate]["data"]["targets"]["cargo-integration"];
        assert_eq!(test["dependsOn"], serde_json::json!(provides), "{krate}");
        assert!(test["inputs"].as_array().unwrap().iter().any(|entry| entry["dependentTasksOutputFiles"] == ".agents/tmp/rca-bins/*"), "{krate}");
    }
}

#[test]
fn each_setup_executable_is_a_separate_cached_deploy_output() {
    // Given wf's external dispatch table and the real build targets
    let root = repo_root();
    let external: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&std::fs::read(root.join("clis/wf/src/infrastructure/external-binaries.json")).unwrap()).unwrap();
    let result = Command::new(root.join("node_modules/.bin/nx")).args(["graph", "--print"]).current_dir(root).env("NX_DAEMON", "false").output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let graph: Value = serde_json::from_slice(&result.stdout).unwrap();
    let projects = graph["graph"]["nodes"].as_object().unwrap();
    let binaries: BTreeSet<_> = external.into_values().chain(["wf".into()]).collect();

    // When the setup deploy targets are compared with the dispatch table
    let owners: BTreeSet<_> = projects.iter().filter(|(_, node)| node["data"]["targets"].get("cargo-build-deploy").is_some()).map(|(name, _)| name.clone()).collect();

    // Then each binary has one cache owner and each platform's build restores precisely that file
    assert_eq!(owners, binaries.iter().map(|name| format!("crate-{name}")).collect());
    let release_owners: BTreeSet<_> = projects.iter().filter(|(_, node)| node["data"]["targets"].get("cargo-build-release").is_some()).map(|(name, _)| name.clone()).collect();
    assert_eq!(release_owners, owners);
    for binary in binaries {
        let targets = &projects[&format!("crate-{binary}")]["data"]["targets"];
        for (name, dir) in [("cargo-build-deploy", ".agents/tmp/deploy-bins"), ("cargo-build-release", "clis/target/release")] {
            let target = &targets[name];
            assert_eq!(target["cache"], true);
            assert_eq!(target["metadata"]["job"], "wf-build");
            assert_eq!(target["outputs"], serde_json::json!([format!("{{workspaceRoot}}/{dir}/{binary}")]));
            assert!(target["options"]["command"].as_str().unwrap().contains(&format!("-p {binary} --bin {binary} ")));
        }
    }
}

#[test]
fn every_contract_test_has_one_cached_nx_target() {
    // Given the contract binary's test catalog and the real Nx graph
    let exe = std::env::current_exe().unwrap();
    let list_tests = |filter: Option<&str>| -> BTreeSet<String> {
        let out = Command::new(&exe).arg("--list").args(filter).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        std::str::from_utf8(&out.stdout).unwrap().lines().filter_map(|line| line.strip_suffix(": test")).map(str::to_string).collect()
    };
    let catalog = list_tests(None);
    let root = repo_root();
    let built = Command::new(root.join("node_modules/.bin/nx")).args(["graph", "--print"]).current_dir(root).env("NX_DAEMON", "false").output().unwrap();
    assert!(built.status.success() && built.stderr.is_empty(), "{}", String::from_utf8_lossy(&built.stderr));
    let graph: Value = serde_json::from_slice(&built.stdout).unwrap();
    let targets = graph["graph"]["nodes"]["crate-pipeline"]["data"]["targets"].as_object().unwrap();

    // When the catalog's module names are compared with the discovered tasks
    let modules: BTreeSet<_> = catalog.iter().map(|test| test.split_once("::").unwrap().0).collect();
    let discovered: BTreeSet<_> = targets.keys().filter_map(|name| name.strip_prefix("cargo-contract-")).collect();

    // Then each module runs through exactly one cached target with its own filter and shared support inputs
    assert_eq!(discovered, modules);
    assert!(!targets.contains_key("cargo-contract"));
    for module in discovered {
        let target = &targets[&format!("cargo-contract-{module}")];
        assert_eq!(target["cache"], true, "{module}");
        let tags = target["metadata"]["tags"].as_array().unwrap();
        for required in ["ring:testing", "package:crate-pipeline", "language:rust", "on:rust", "run:flow"] {
            assert!(tags.iter().any(|tag| tag == required), "{module}: missing {required}");
        }
        let filter = target["options"]["command"].as_str().unwrap().split_whitespace().last().unwrap();
        assert_eq!(filter, format!("{module}::"));
        let expected = catalog.iter().filter(|test| test.starts_with(filter)).cloned().collect();
        assert_eq!(list_tests(Some(filter)), expected, "{module}");
        assert!(target["inputs"].as_array().unwrap().iter().any(|entry| entry["fileset"] == "{projectRoot}/tests/nx_contract_support/**/*"));
    }
}

#[test]
fn a_cached_nx_target_that_writes_files_declares_them_as_outputs() {
    // Given the target defaults of the workspace's nx.json
    let targets = target_defaults();

    // When the targets known to write files are read
    let missing: Vec<&str> = FILE_WRITING.iter().copied().filter(|name| targets.get(*name).is_none_or(|t| t["cache"] != true || outputs_of(t) == 0)).collect();

    // Then each is cached and lists at least one output
    assert!(missing.is_empty(), "cached, file-writing targets without `outputs` in nx.json: {missing:?}");
}

#[test]
fn every_cached_nx_target_is_either_a_known_verdict_or_a_declared_file_writer() {
    // Given the target defaults of the workspace's nx.json
    let targets = target_defaults();

    // When each cached target is sorted into verdict-only, file-writing, or neither
    let unknown: Vec<&str> = targets
        .iter()
        .filter(|(_, t)| t["cache"] == true)
        .map(|(name, _)| name.as_str())
        .filter(|name| !is_verdict_only(name) && !FILE_WRITING.contains(name))
        .collect();

    // Then none is left unclassified, so a new cached target must say what it writes
    assert!(unknown.is_empty(), "cached targets not classified as verdict-only or file-writing (add them to FILE_WRITING with `outputs`, or make them verdicts): {unknown:?}");
}

/// The folder a `test:integration` script points `WF_TEST_OUTPUT_DIR` at, as a workspace-relative path (its `D="$PWD/<path>"`, resolved from the package dir).
fn records_folder(package_dir: &std::path::Path, script: &str) -> Option<String> {
    let rest = script.split("D=\"$PWD/").nth(1)?;
    let relative = rest.split('"').next()?;
    let mut parts: Vec<String> = package_dir.strip_prefix(repo_root()).ok()?.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    for part in relative.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            other => parts.push(other.to_string()),
        }
    }
    Some(parts.join("/"))
}

fn package_dirs() -> Vec<std::path::PathBuf> {
    ["backend", "clis", "libraries", "frontend"]
        .iter()
        .filter_map(|top| std::fs::read_dir(repo_root().join(top)).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|dir| dir.join("package.json").is_file())
        .collect()
}

#[test]
fn a_package_integration_script_that_sets_its_records_folder_declares_that_folder_as_an_output() {
    // Given every package whose test:integration script points WF_TEST_OUTPUT_DIR at a folder of its own
    let mut setting: Vec<String> = Vec::new();
    let mut wrong: Vec<String> = Vec::new();
    for dir in package_dirs() {
        let package: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("package.json")).unwrap()).unwrap();
        let script = package["scripts"]["test:integration"].as_str().unwrap_or_default();
        let outputs: Vec<&str> = package["nx"]["targets"]["test:integration"]["outputs"].as_array().map(|o| o.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let name = package["name"].as_str().unwrap_or_default().to_string();

        // When the folder the script sets is compared with the outputs the target declares
        let Some(folder) = records_folder(&dir, script) else {
            if outputs.iter().any(|o| o.contains(".agents/tmp/test-output")) {
                wrong.push(format!("{name}: declares a records output but its script sets no folder"));
            }
            continue;
        };
        setting.push(name.clone());
        let declared = format!("{{workspaceRoot}}/{folder}");

        // Then the folder is declared, is under the shared records root, and the script removes it before the run
        if !outputs.contains(&declared.as_str()) {
            wrong.push(format!("{name}: the script writes {folder} but outputs are {outputs:?}"));
        }
        if !folder.starts_with(".agents/tmp/test-output/") {
            wrong.push(format!("{name}: {folder} is outside .agents/tmp/test-output, where the integration shard looks for records"));
        }
        if !script.contains("rm -rf \"$D\"") || !script.contains("WF_TEST_OUTPUT_DIR=\"$D\"") {
            wrong.push(format!("{name}: the script must remove the folder first and pass it as WF_TEST_OUTPUT_DIR"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
