use crate::test_plan::glob_matches;
use crate::verify::{affected, is_code, owning_dir, Package};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

pub(crate) struct CheckProject {
    pub name: String,
    pub dir: String,
    targets: BTreeMap<String, Vec<String>>,
    shared_inputs: Option<Vec<String>>,
    deps: Vec<String>,
}

pub(crate) struct CheckTask<'a> {
    pub project: &'a CheckProject,
    pub script: &'a str,
    pub target: &'a str,
}

pub(crate) fn discover(root: &Path) -> Result<Vec<CheckProject>, String> {
    let listed = Command::new("git").args(["ls-files", "-z", "--", "**/project.json"]).current_dir(root).output().map_err(|e| format!("git ls-files: {e}"))?;
    if !listed.status.success() {
        return Err(format!("git ls-files: {}", String::from_utf8_lossy(&listed.stderr)));
    }
    let mut projects = Vec::new();
    for file in String::from_utf8_lossy(&listed.stdout).split_terminator('\0') {
        let Some((dir, _)) = file.rsplit_once('/') else { continue };
        if dir.starts_with("references/") || root.join(dir).join("package.json").is_file() {
            continue;
        }
        let text = match std::fs::read_to_string(root.join(file)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{file}: {error}")),
        };
        let manifest: Value = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
        let name = manifest["name"].as_str().ok_or_else(|| format!("{file}: no Nx project name"))?;
        let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
        let targets = manifest["targets"].as_object().into_iter().flatten()
            .map(|(target, config)| (target.clone(), strings(&config["inputs"]))).collect();
        let layer_checks = &manifest["metadata"]["layerChecks"];
        let shared_inputs = layer_checks.is_object().then(|| {
            layer_checks["sharedInputs"].as_str().map(|name| strings(&manifest["namedInputs"][name])).unwrap_or_default()
        });
        let deps = manifest["implicitDependencies"].as_array().into_iter().flatten().filter_map(Value::as_str)
            .filter(|name| !name.starts_with('!')).map(str::to_string).collect();
        projects.push(CheckProject { name: name.to_string(), dir: dir.to_string(), targets, shared_inputs, deps });
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(projects)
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

impl CheckProject {
    pub(crate) fn owns_layer_path(&self, path: &str) -> bool {
        self.shared_inputs.is_some() && owning_dir(path, &[&self.dir]) == self.dir
    }

    fn shared_change(&self, files: &[String]) -> bool {
        self.shared_inputs.as_ref().is_some_and(|inputs| files.iter().any(|file| inputs.iter().any(|input| input_matches(input, &self.dir, file))))
    }

    fn ring_lint(&self, path: &str) -> Option<String> {
        let (ring, _) = path.strip_prefix(&self.dir)?.strip_prefix('/')?.split_once('/')?;
        let target = format!("lint:{ring}");
        self.targets.contains_key(&target).then_some(target)
    }
}

pub(crate) fn touches_layers(files: &[String], projects: &[CheckProject]) -> bool {
    projects.iter().any(|project| project.shared_change(files) || files.iter().any(|file| project.owns_layer_path(file)))
}

pub(crate) fn package_lint_files(files: &[String], projects: &[CheckProject]) -> Vec<String> {
    files.iter().filter(|file| !projects.iter().any(|project| project.owns_layer_path(file))).cloned().collect()
}

pub(crate) fn select<'a>(files: Option<&[String]>, packages: &[Package], projects: &'a [CheckProject]) -> Vec<CheckTask<'a>> {
    let code_files: Vec<String> = files.into_iter().flatten().filter(|file| is_code(file)).cloned().collect();
    let reached = reached(&code_files, packages, projects);
    let mut tasks = Vec::new();
    for project in projects {
        let owned: Vec<&String> = files.into_iter().flatten().filter(|file| project.owns_layer_path(file)).collect();
        let shared = files.is_some_and(|files| project.shared_change(files));
        if files.is_some() && !shared && owned.is_empty() && !reached.contains(&project.name) {
            continue;
        }
        let lint: Option<Vec<_>> = owned.iter().map(|file| project.ring_lint(file)).collect();
        let scoped = !owned.is_empty() && !shared && lint.is_some();
        for (target, inputs) in &project.targets {
            let script = match target.as_str() {
                "lint" | "test:unit" if scoped => continue,
                "check:imports" if project.shared_inputs.is_some() => "lint",
                other if other.starts_with("lint:") => {
                    if !scoped || !lint.as_ref().is_some_and(|lint| lint.contains(target)) {
                        continue;
                    }
                    "lint"
                }
                other if other.starts_with("test:unit:") => {
                    if !scoped || !owned.iter().any(|file| {
                        inputs.iter().any(|input| input_matches(input, &project.dir, file)) &&
                            !inputs.iter().filter_map(|input| input.strip_prefix('!')).any(|input| input_matches(input, &project.dir, file))
                    }) {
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
