use crate::verify::{affected, Package};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

pub(crate) struct CheckProject {
    pub name: String,
    pub dir: String,
    pub targets: HashSet<String>,
    deps: Vec<String>,
}

pub(crate) fn discover(root: &Path, packages: &[Package]) -> Result<Vec<CheckProject>, String> {
    let listed = Command::new("git").args(["ls-files", "-z", "--", "project.json", "**/project.json"]).current_dir(root).output().map_err(|e| format!("git ls-files: {e}"))?;
    if !listed.status.success() {
        return Err(format!("git ls-files: {}", String::from_utf8_lossy(&listed.stderr)));
    }
    let mut projects = Vec::new();
    for file in String::from_utf8_lossy(&listed.stdout).split_terminator('\0') {
        let Some((dir, _)) = file.rsplit_once('/') else { continue };
        if dir.starts_with("references/") || packages.iter().any(|package| package.dir == dir) {
            continue;
        }
        let text = match std::fs::read_to_string(root.join(file)) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{file}: {error}")),
        };
        let manifest: Value = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
        let name = manifest["name"].as_str().ok_or_else(|| format!("{file}: no Nx project name"))?;
        let targets = manifest["targets"].as_object().into_iter().flat_map(|targets| targets.keys().cloned()).collect();
        let deps = manifest["implicitDependencies"].as_array().into_iter().flatten().filter_map(Value::as_str)
            .filter(|name| !name.starts_with('!')).map(str::to_string).collect();
        projects.push(CheckProject { name: name.to_string(), dir: dir.to_string(), targets, deps });
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(projects)
}

pub(crate) fn reached(files: &[String], packages: &[Package], projects: &[CheckProject]) -> Vec<String> {
    let graph: Vec<Package> = packages.iter().map(|p| Package { name: p.name.clone(), dir: p.dir.clone(), deps: p.deps.clone() })
        .chain(projects.iter().map(|p| Package { name: p.name.clone(), dir: p.dir.clone(), deps: p.deps.clone() })).collect();
    affected(files, &graph)
}
