use crate::infrastructure::test_plan::glob_matches;
use crate::infrastructure::verify::{affected, is_code, owning_dir, Package};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

pub(crate) struct CheckProject {
    pub name: String,
    pub dir: String,
    targets: BTreeMap<String, Vec<String>>,
    own_scopes: BTreeMap<String, Vec<String>>,
    shared_inputs: Option<Vec<String>>,
    deps: Vec<String>,
}

pub(crate) struct CheckTask<'a> {
    pub project: &'a CheckProject,
    pub script: &'a str,
    pub target: &'a str,
}

pub(crate) fn discover(root: &Path) -> Result<Vec<CheckProject>, String> {
    let listed = waits::output(Command::new("git").args(["ls-files", "-z", "--", "**/project.json"]).current_dir(root), std::time::Duration::from_secs(300)).map_err(|e| format!("git ls-files: {e}"))?;
    if !listed.status.success() {
        return Err(format!("git ls-files: {}", String::from_utf8_lossy(&listed.stderr)));
    }
    let mut projects = Vec::new();
    for file in String::from_utf8_lossy(&listed.stdout).split_terminator('\0') {
        let Some((dir, _)) = file.rsplit_once('/') else { continue };
        if dir.starts_with("references/") {
            continue;
        }
        let text = match std::fs::read_to_string(root.join(file)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{file}: {error}")),
        };
        let manifest: Value = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
        // A package keeps its own targets in package.json; its project.json is read only when it opts into layer-scoped checks.
        if root.join(dir).join("package.json").is_file() && !manifest["metadata"]["layerChecks"].is_object() {
            continue;
        }
        let name = manifest["name"].as_str().ok_or_else(|| format!("{file}: no Nx project name"))?;
        let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
        let targets = manifest["targets"].as_object().into_iter().flatten()
            .map(|(target, config)| (target.clone(), strings(&config["inputs"]))).collect();
        let own_scopes = manifest["targets"].as_object().into_iter().flatten()
            .filter_map(|(target, config)| Some((target.clone(), command_scopes(config)?))).collect();
        let layer_checks = &manifest["metadata"]["layerChecks"];
        let shared_inputs = layer_checks.is_object().then(|| {
            layer_checks["sharedInputs"].as_str().map(|name| strings(&manifest["namedInputs"][name])).unwrap_or_default()
        });
        let deps = manifest["implicitDependencies"].as_array().into_iter().flatten().filter_map(Value::as_str)
            .filter(|name| !name.starts_with('!')).map(str::to_string).collect();
        projects.push(CheckProject { name: name.to_string(), dir: dir.to_string(), targets, own_scopes, shared_inputs, deps });
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(projects)
}

/// The paths a `vitest run <paths>` target tests, repo-relative: the layer that target owns. A target without such a command owns whatever its inputs match.
fn command_scopes(config: &Value) -> Option<Vec<String>> {
    let command = config["options"]["command"].as_str()?;
    let cwd = config["options"]["cwd"].as_str().unwrap_or(".").trim_end_matches('/');
    let args: Vec<&str> = command.strip_prefix("vitest run")?.split_whitespace().filter(|arg| !arg.starts_with('-')).collect();
    Some(args.into_iter().map(|arg| if cwd == "." { arg.to_string() } else { format!("{cwd}/{arg}") }).collect())
}

/// Adds the Nx graph's edges to the projects' own: a feature that imports a library or a database package is reached with it, whatever its `project.json` declares.
pub(crate) fn add_nx_edges(projects: &mut [CheckProject], packages: &[Package], edges: &[(String, String)]) {
    let named: BTreeMap<String, String> = packages.iter().map(|p| (p.dir.clone(), p.name.clone())).chain(projects.iter().map(|p| (p.dir.clone(), p.name.clone()))).collect();
    for (from, to) in edges {
        let Some(dep) = named.get(to) else { continue };
        if let Some(project) = projects.iter_mut().find(|p| &p.dir == from) {
            if &project.name != dep && !project.deps.contains(dep) {
                project.deps.push(dep.clone());
            }
        }
    }
}

fn reached(files: &[String], packages: &[Package], projects: &[CheckProject]) -> Vec<String> {
    let graph: Vec<Package> = packages.iter().map(|p| Package { name: p.name.clone(), dir: p.dir.clone(), deps: p.deps.clone() })
        .chain(projects.iter().map(|p| Package { name: p.name.clone(), dir: p.dir.clone(), deps: p.deps.clone() })).collect();
    affected(files, &graph)
}

fn input_matches(input: &str, dir: &str, path: &str) -> bool {
    if let Some(glob) = input.strip_prefix("{workspaceRoot}/") {
        glob_matches(glob, path)
    } else if let Some(glob) = input.strip_prefix("{projectRoot}/") {
        path.strip_prefix(dir).and_then(|path| path.strip_prefix('/')).is_some_and(|path| glob_matches(glob, path))
    } else {
        false
    }
}

fn matches_inputs(inputs: &[String], dir: &str, path: &str) -> bool {
    inputs.iter().any(|input| input_matches(input, dir, path))
        && !inputs.iter().filter_map(|input| input.strip_prefix('!')).any(|input| input_matches(input, dir, path))
}

impl CheckProject {
    pub(crate) fn owns_layer_path(&self, path: &str) -> bool {
        self.shared_inputs.is_some() && owning_dir(path, &[&self.dir]) == self.dir
    }

    fn shared_change(&self, files: &[String]) -> bool {
        self.shared_inputs.as_ref().is_some_and(|inputs| files.iter().any(|file| inputs.iter().any(|input| input_matches(input, &self.dir, file))))
    }

    fn owns_test_path(&self, target: &str, path: &str) -> bool {
        self.own_scopes.get(target).is_none_or(|scopes| scopes.iter().any(|scope| path.starts_with(scope.as_str())))
    }

    fn matching_inputs(&self, prefix: &str, path: &str) -> bool {
        self.targets.iter().any(|(target, inputs)| target.starts_with(prefix) && matches_inputs(inputs, &self.dir, path))
    }
}

pub(crate) fn touches_layers(files: &[String], projects: &[CheckProject]) -> bool {
    projects.iter().any(|project| project.shared_change(files) || files.iter().any(|file| {
        project.owns_layer_path(file) || project.matching_inputs("test:unit:", file) || project.matching_inputs("check:bundle:", file)
    }))
}

pub(crate) fn package_lint_files(files: &[String], projects: &[CheckProject]) -> Vec<String> {
    files.iter().filter(|file| !projects.iter().any(|project| project.owns_layer_path(file))).cloned().collect()
}

pub(crate) fn select<'a>(files: Option<&[String]>, packages: &[Package], projects: &'a [CheckProject]) -> Vec<CheckTask<'a>> {
    let code_files: Vec<String> = files.into_iter().flatten().filter(|file| is_code(file)).cloned().collect();
    let reached = reached(&code_files, packages, projects);
    let mut tasks = Vec::new();
    let changed = files.unwrap_or_default();
    for project in projects {
        let owned: Vec<&String> = changed.iter().filter(|file| project.owns_layer_path(file)).collect();
        let shared = project.shared_change(changed);
        let units_changed = changed.iter().any(|file| project.matching_inputs("test:unit:", file));
        let affected = files.is_none() || shared || !owned.is_empty() || units_changed || reached.contains(&project.name);
        let scoped = (!owned.is_empty() || units_changed)
            && !shared
            && owned.iter().all(|file| project.matching_inputs("lint:", file));
        for (target, inputs) in &project.targets {
            let script = match target.as_str() {
                other if other.starts_with("check:bundle:") => {
                    if files.is_some() && !changed.iter().any(|file| matches_inputs(inputs, &project.dir, file)) {
                        continue;
                    }
                    "check:bundle"
                }
                _ if !affected => continue,
                "lint" | "test:unit" if scoped => continue,
                "check:imports" if project.shared_inputs.is_some() => "lint",
                other if other.starts_with("lint:") => {
                    if !scoped || !owned.iter().any(|file| matches_inputs(inputs, &project.dir, file)) {
                        continue;
                    }
                    "lint"
                }
                other if other.starts_with("test:unit:") => {
                    // a ring's own tests, and the contract tests (data, adapters) of the rings that import a changed ring: their inputs name it
                    let contract = matches!(other.strip_prefix("test:unit:"), Some("data" | "adapters"));
                    if !scoped || !changed.iter().any(|file| matches_inputs(inputs, &project.dir, file) && (contract || project.owns_test_path(target, file))) {
                        continue;
                    }
                    "test:unit"
                }
                other => other,
            };
            tasks.push(CheckTask { project, script, target });
        }
    }
    tasks
}

#[cfg(test)]
mod nx_edge_tests {
    use super::*;

    fn project(name: &str, dir: &str) -> CheckProject {
        CheckProject { name: name.into(), dir: dir.into(), targets: BTreeMap::new(), own_scopes: BTreeMap::new(), shared_inputs: None, deps: Vec::new() }
    }

    #[test]
    fn given_a_feature_project_that_imports_a_package_when_the_nx_edges_are_added_then_a_change_to_the_package_reaches_it() {
        // Given a project.json-only feature with no declared dependency, and a package it imports
        let mut projects = vec![project("feature-dashboards", "features/dashboards")];
        let packages = vec![Package { name: "@db/ci-store".into(), dir: "dbs/ci-store".into(), deps: Vec::new() }];

        // When the Nx edge is added and the package's bindings change
        add_nx_edges(&mut projects, &packages, &[("features/dashboards".into(), "dbs/ci-store".into())]);
        let reached = reached(&["dbs/ci-store/bindings/CiJob.ts".to_string()], &packages, &projects);

        // Then the feature is reached with it
        assert!(reached.contains(&"feature-dashboards".to_string()), "{reached:?}");
    }
}
