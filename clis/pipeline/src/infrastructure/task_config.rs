//! Static checks of the resolved Nx targets used by the local gate and CI.
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

struct Package {
    name: String,
    dir: String,
}

fn workspace_packages(root: &Path) -> Result<Vec<Package>, String> {
    let out = Command::new("pnpm")
        .args(["ls", "-r", "--depth", "-1", "--json"])
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run pnpm: {e}"))?;
    if !out.status.success() {
        return Err(format!("pnpm ls -r failed with exit {}", out.status.code().unwrap_or(1)));
    }
    let listed: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("pnpm ls printed unreadable JSON: {e}"))?;
    let listed = listed.as_array().cloned().unwrap_or_default();
    let mut packages = Vec::new();
    for p in &listed {
        let (Some(name), Some(path)) = (p["name"].as_str(), p["path"].as_str()) else { continue };
        let rel = Path::new(path).strip_prefix(root).ok().map(Path::to_path_buf).or_else(|| {
            let canonical_root = std::fs::canonicalize(root).ok()?;
            let canonical_path = std::fs::canonicalize(path).ok()?;
            canonical_path.strip_prefix(canonical_root).ok().map(Path::to_path_buf)
        });
        let Some(rel) = rel else { continue };
        if rel.as_os_str().is_empty() {
            continue;
        }
        packages.push(Package { name: name.to_string(), dir: rel.to_string_lossy().into_owned() });
    }
    Ok(packages)
}

fn owning_dir<'a>(file: &str, dirs: &[&'a str]) -> &'a str {
    let normalized = file.replace('\\', "/");
    let normalized = normalized.strip_prefix("./").unwrap_or(&normalized);
    dirs.iter().filter(|d| normalized.starts_with(&format!("{d}/"))).max_by_key(|d| d.len()).copied().unwrap_or("")
}

pub(crate) const EXCEPTIONS: &str = "clis/pipeline/data/task-config-exceptions.json";

fn read(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The workspace's own `nx` (`node_modules/.bin/nx`); `WF_NX_BIN` stands in for it in tests.
fn engine(root: &Path) -> Result<std::path::PathBuf, String> {
    if let Some(b) = std::env::var_os("WF_NX_BIN").filter(|b| !b.is_empty()) {
        return Ok(std::path::PathBuf::from(b));
    }
    let nx = root.join("node_modules/.bin/nx");
    if nx.is_file() { Ok(nx) } else { Err(format!("no nx at {}: the workspace is not installed", nx.display())) }
}

fn graph(root: &Path) -> Result<Value, String> {
    let file = tempfile::Builder::new().suffix(".json").tempfile().map_err(|e| e.to_string())?;
    let output = waits::output(Command::new(engine(root)?)
        .args(["graph", "--file"])
        .arg(file.path())
        .current_dir(root)
        .env("NX_DAEMON", "false")
        .env("NX_NO_CLOUD", "true")
        .env("NX_ISOLATE_PLUGINS", "false"), std::time::Duration::from_secs(600))
        .map_err(|e| format!("cannot read Nx project graph: {e}"))?;
    if !output.status.success() {
        return Err(format!("Nx project graph failed: {}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)));
    }
    read(file.path())
}

/// A file that decides which projects exist, how they depend on each other, or what a task hashes.
fn shapes_the_nx_graph(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    matches!(file, "nx.json" | ".nxignore" | ".gitignore" | "tsconfig.base.json") || file.starts_with("tooling/nx/") || (file.starts_with("e2e/") && file.ends_with(".lua")) || matches!(name, "package.json" | "project.json" | "Cargo.toml")
}

pub(crate) fn relevant(file: &str) -> bool {
    shapes_the_nx_graph(file) || matches!(file, EXCEPTIONS | "pnpm-workspace.yaml")
        || file.rsplit('/').next().is_some_and(|name| name.starts_with(".oxlintrc"))
}

fn managed(target: &str) -> bool {
    matches!(target, "lint" | "check:imports" | "typecheck" | "test:unit" | "test:flow" | "test:integration")
        || target.starts_with("cargo-")
        || ["lint:", "test:unit:", "test:flow:", "test:verify:", "e2e-", "replay-"].iter().any(|prefix| target.starts_with(prefix))
}

fn path_input(path: &str) -> bool {
    let path = path.strip_prefix('!').unwrap_or(path);
    path.starts_with("{workspaceRoot}/") || path.starts_with("{projectRoot}/")
}

fn inputs_valid(inputs: &Value, named: &Value, defaults: &Value) -> bool {
    inputs.as_array().is_some_and(|inputs| !inputs.is_empty() && inputs.iter().all(|input| {
        if let Some(name) = input.as_str() {
            let local = name.strip_prefix('^').unwrap_or(name);
            path_input(name) || named.get(local).is_some() || defaults.get(local).is_some()
        } else if let Some(file) = input.get("fileset") {
            file.as_str().is_some_and(path_input)
        } else {
            input.as_object().is_some_and(|obj| {
                obj.keys().any(|key| matches!(key.as_str(), "input" | "env" | "runtime" | "externalDependencies" | "dependentTasksOutputFiles"))
            })
        }
    }))
}

fn has_source_input(inputs: &Value, dir: &str, named: &Value, defaults: &Value, depth: usize) -> bool {
    depth < 16 && inputs.as_array().is_some_and(|inputs| inputs.iter().any(|input| {
        let Some(name) = input.as_str().or_else(|| input["fileset"].as_str()) else { return false };
        if name.starts_with("{projectRoot}/") {
            return true;
        }
        if let Some(path) = name.strip_prefix("{workspaceRoot}/") {
            return dir == "." || path.strip_prefix(dir).is_some_and(|path| path.starts_with('/'));
        }
        named.get(name).or_else(|| defaults.get(name)).is_some_and(|inputs| has_source_input(inputs, dir, named, defaults, depth + 1))
    }))
}

fn dependency_valid(dependency: &Value, own: &Map<String, Value>, nodes: &Map<String, Value>) -> bool {
    if let Some(name) = dependency.as_str() {
        return name.strip_prefix('^').is_some_and(|name| !name.is_empty()) || own.contains_key(name)
            || name.split_once(':').is_some_and(|(project, target)| {
                nodes.get(project).and_then(|node| node["data"]["targets"].get(target)).is_some()
            });
    }
    let Some(target) = dependency.get("target").and_then(Value::as_str) else { return false };
    match dependency.get("projects") {
        None => dependency["dependencies"] == true || own.contains_key(target),
        Some(Value::Array(projects)) => projects.iter().all(|name| {
            name.as_str().and_then(|name| nodes.get(name)).and_then(|node| node["data"]["targets"].get(target)).is_some()
        }),
        Some(Value::String(projects)) => matches!(projects.as_str(), "self" | "dependencies"),
        _ => false,
    }
}

fn audit(graph: &Value, defaults: &Value, exceptions: &Value, packages: &[Package], cargo_projects: &[String]) -> Result<Value, String> {
    let nodes = graph["graph"]["nodes"].as_object().filter(|nodes| !nodes.is_empty()).ok_or("Nx graph contains no projects")?;
    let exceptions = exceptions.as_object().ok_or("task config exceptions must be a project-to-reason object")?;
    let mut findings = Vec::new();
    for package in packages {
        if !nodes.values().any(|node| node["data"]["root"] == package.dir) {
            findings.push(format!("{}: workspace package at {} has no Nx project", package.name, package.dir));
        }
    }
    for project in cargo_projects {
        if !nodes.get(project).is_some_and(|node| node["data"]["targets"].get("cargo-clippy").is_some()) {
            findings.push(format!("{project}: Cargo package needs an Nx cargo-clippy target"));
        }
    }
    let mut checked = 0;
    let empty = Map::new();
    for (project, node) in nodes {
        let data = &node["data"];
        let targets = data["targets"].as_object().unwrap_or(&empty);
        let unlinted = !targets.contains_key("lint") && !targets.contains_key("cargo-clippy");
        let has_tag = |tag: &str| data["tags"].as_array().is_some_and(|tags| tags.iter().any(|item| item == tag));
        let dir = data["root"].as_str().unwrap_or(".");
        let generated = (dir.starts_with("e2e/") && has_tag("e2e"))
            || (project.starts_with("cargo-") && has_tag("rust") && targets.is_empty());
        if unlinted && !generated && !exceptions.contains_key(project) {
            findings.push(format!("{project}: no lint or cargo-clippy target. Add the target or document which lint covers the package."));
        }
        for (target, config) in targets {
            let cache = config["cache"] == true;
            if !cache && !managed(target) {
                continue;
            }
            checked += 1;
            let mut problem = |reason: &str| findings.push(format!("{project}:{target}: {reason}"));
            if !cache {
                problem("set cache: true for this check");
            }
            let inputs = &config["inputs"];
            let named = &data["namedInputs"];
            if !inputs_valid(inputs, named, defaults) {
                problem("declare valid cache inputs");
            } else if (target == "lint" || target.starts_with("lint:") || target == "cargo-clippy")
                && !has_source_input(inputs, dir, named, defaults, 0)
            {
                problem("include the project's linted files in the cache inputs");
            }
            if config.get("outputs").is_some_and(|outputs| !outputs.as_array().is_some_and(|outputs| outputs.iter().all(|output| {
                output.as_str().is_some_and(|path| path_input(path) && !path.starts_with('!') && !path.split('/').any(|part| part == ".."))
            }))) {
                problem("declare cache outputs under {projectRoot} or {workspaceRoot}");
            }
            if config.get("dependsOn").is_some_and(|deps| !deps.as_array().is_some_and(|deps| deps.iter().all(|dep| dependency_valid(dep, targets, nodes)))) {
                problem("dependsOn names a missing or invalid task");
            }
            if target == "cargo-clippy" && !config["inputs"].as_array().is_some_and(|inputs| inputs.iter().any(|input| input["externalDependencies"] == json!([]))) {
                problem("Rust lint inputs must exclude npm dependencies");
            }
        }
    }
    for (project, reason) in exceptions {
        let targets = &nodes.get(project).unwrap_or(&Value::Null)["data"]["targets"];
        if !nodes.contains_key(project) || targets.get("lint").is_some() || targets.get("cargo-clippy").is_some() {
            findings.push(format!("{project}: remove the stale lint exception"));
        }
        if reason.as_str().is_none_or(|reason| reason.trim().is_empty()) {
            findings.push(format!("{project}: explain the lint exception"));
        }
    }
    Ok(json!({ "ok": findings.is_empty(), "projects": nodes.len(), "tasks": checked, "findings": findings }))
}

/// Whether a package opts in to a project per crate (`"nx": {"cargoCrates": true}`): Nx then keys its suites on the crates it builds and runs.
fn opts_in_to_crate_projects(root: &Path, dir: &str) -> bool {
    let manifest = std::fs::read_to_string(root.join(dir).join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    manifest.is_some_and(|m| m["nx"]["cargoCrates"] == json!(true))
}

/// `a/b/../c` as `a/c`: path dependencies climb out of their crate.
fn normalize(path: &Path) -> std::path::PathBuf {
    let mut out = std::path::PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// The Nx projects that must lint Rust: one per crate of the cargo workspaces, unless a package that wraps the crate lints it itself.
fn cargo_lint_projects(root: &Path, packages: &[Package]) -> Result<Vec<String>, String> {
    let package_dirs: Vec<&str> = packages.iter().map(|package| package.dir.as_str()).collect();
    let opted_in: HashSet<&str> = package_dirs.iter().copied().filter(|dir| opts_in_to_crate_projects(root, dir)).collect();
    Ok(crates(root)?.into_iter().filter_map(|(name, dir)| {
        let owner = owning_dir(&format!("{dir}/Cargo.toml"), &package_dirs);
        (owner.is_empty() || opted_in.contains(owner)).then(|| format!("crate-{name}"))
    }).collect())
}

/// The name and directory of every crate of the repo's cargo workspaces.
fn crates(root: &Path) -> Result<Vec<(String, String)>, String> {
    let listed = waits::output(Command::new("git").args(["ls-files", "*Cargo.toml"]).current_dir(root), std::time::Duration::from_secs(300)).map_err(|e| format!("git ls-files: {e}"))?;
    let read = |file: &str| -> Result<toml::Table, String> { std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?.parse().map_err(|e| format!("{file}: {e}")) };
    let mut out = Vec::new();
    for manifest in String::from_utf8_lossy(&listed.stdout).lines().filter(|m| !m.starts_with("references/")) {
        let table = read(manifest)?;
        let Some(workspace) = table.get("workspace") else { continue };
        let home = Path::new(manifest).parent().unwrap_or(Path::new(""));
        let members = workspace.get("members").and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(|member| home.join(member));
        for dir in table.contains_key("package").then(|| home.to_path_buf()).into_iter().chain(members) {
            let dir = normalize(&dir).to_string_lossy().to_string();
            let member = read(&format!("{dir}/Cargo.toml"))?;
            let name = member.get("package").and_then(|p| p.get("name")).and_then(toml::Value::as_str).ok_or_else(|| format!("{dir}/Cargo.toml has no package name"))?;
            out.push((name.to_string(), dir));
        }
    }
    Ok(out)
}

pub(crate) fn run(root: &Path) -> i32 {
    let report = (|| {
        let defaults = read(&root.join("nx.json"))?;
        let exceptions = read(&root.join(EXCEPTIONS))?;
        let packages = workspace_packages(root)?;
        let cargo_projects = cargo_lint_projects(root, &packages)?;
        audit(&graph(root)?, &defaults["namedInputs"], &exceptions, &packages, &cargo_projects)
    })().unwrap_or_else(|error: String| json!({ "ok": false, "findings": [error] }));
    println!("{report}");
    i32::from(report["ok"] != true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_cross_project_build_dependencies_when_validating_then_only_existing_tasks_pass() {
        // Given a build provider and a local task whose name also contains a colon
        let nodes = json!({"provider":{"data":{"targets":{"cargo-build-native":{},"build:native":{}}}}});
        let own = json!({"test:unit":{}});
        let valid = |name| dependency_valid(&json!(name), own.as_object().unwrap(), nodes.as_object().unwrap());

        // When Nx dependencies name a local task or a task in another project
        // Then valid references pass and missing projects or targets still fail
        assert!(valid("test:unit"));
        assert!(valid("provider:cargo-build-native"));
        assert!(valid("provider:build:native"));
        assert!(!valid("absent:cargo-build-native"));
        assert!(!valid("provider:absent"));
    }

    #[test]
    fn given_the_task_graph_when_a_package_loses_lint_or_invalidates_cache_config_then_the_report_names_it() {
        // Given a lint target with an inherited input and a dependency on a local task
        let mut graph = json!({"graph":{"nodes":{"pkg":{"data":{"root":"pkg","targets":{
            "lint":{"cache":true,"inputs":["default"],"dependsOn":["prepare"]},
            "prepare":{"outputs":[]}
        }}}}}});
        let defaults = json!({"default":["{projectRoot}/**/*"]});
        let exceptions = json!({});
        let new = [Package { name: "new".into(), dir: "new".into() }];

        // When the lint target is valid, the check passes
        assert_eq!(audit(&graph, &defaults, &exceptions, &[], &[]).unwrap()["ok"], true);

        // When another package is absent from the graph and lint metadata is malformed
        let lint = &mut graph["graph"]["nodes"]["pkg"]["data"]["targets"]["lint"];
        lint["inputs"] = json!(["missing"]);
        lint["outputs"] = json!(["../outside"]);
        lint["dependsOn"] = json!(["missing"]);
        lint["cache"] = json!(false);
        let report = audit(&graph, &defaults, &exceptions, &new, &["crate-new".into()]).unwrap();

        // Then the report names the package and each broken part of the lint target
        assert_eq!(report["findings"].as_array().unwrap().len(), 6);
        assert_eq!(report["ok"], false);
        assert!(report["findings"].to_string().contains("pkg:lint"));
        assert!(report["findings"].to_string().contains("new: workspace package"));
        assert!(report["findings"].to_string().contains("crate-new: Cargo package"));

        graph["graph"]["nodes"]["pkg"]["data"]["targets"].as_object_mut().unwrap().remove("lint");
        assert_eq!(audit(&graph, &defaults, &exceptions, &[], &[]).unwrap()["ok"], false);
        assert_eq!(audit(&graph, &defaults, &json!({"pkg":"lint runs through its owner"}), &[], &[]).unwrap()["ok"], true);
    }

    #[test]
    fn given_a_staged_source_edit_when_checking_for_task_metadata_changes_then_no_static_audit_is_needed() {
        // Given source, package metadata and shared config, only the metadata can alter the task setup.
        assert!(!relevant("clis/t3-serve/src/lib.rs"));
        assert!(!relevant("libraries/logging/ts/src/types.ts"));
        assert!(!relevant("docs/solutions/ci/cache-layers.md"));
        assert!(relevant("libraries/logging/ts/package.json"));
        assert!(relevant("frontend/.oxlintrc.json"));
        assert!(relevant("nx.json"));
    }
}
