//! What the package manager's lock file says one package of the workspace reaches. A change for another package (a tool of its own) ships nothing.
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use yaml_rust2::{Yaml, YamlLoader};

/// The locked packages the importer `top` of a lock file reaches, each with its version.
pub(crate) fn closure(lock: &str, top: &str) -> Result<BTreeSet<String>, String> {
    let docs = YamlLoader::load_from_str(lock).map_err(|e| e.to_string())?;
    let doc = docs.first().unwrap_or(&Yaml::Null);
    let importers = &doc["importers"];
    let snapshots = &doc["snapshots"];
    let (mut seen, mut dirs, mut keys) = (BTreeSet::new(), vec![(top.to_string(), true)], Vec::new());
    let mut visited_dirs = BTreeSet::new();
    while let Some((dir, top_level)) = dirs.pop() {
        if !visited_dirs.insert(dir.clone()) {
            continue;
        }
        // a library's dev tools are not in the app: only the deployable's own devDependencies count
        let sections: &[&str] = if top_level { &["dependencies", "devDependencies", "optionalDependencies"] } else { &["dependencies", "optionalDependencies"] };
        for section in sections {
            for (name, entry) in importers[dir.as_str()][*section].as_hash().into_iter().flatten() {
                let (Some(name), Some(version)) = (name.as_str(), entry["version"].as_str()) else { continue };
                match version.strip_prefix("link:") {
                    Some(link) => dirs.push((normalize(&Path::new(&dir).join(link)), false)),
                    None => keys.push(key(name, version)),
                }
            }
        }
    }
    while let Some(k) = keys.pop() {
        if !seen.insert(k.clone()) {
            continue;
        }
        for section in ["dependencies", "optionalDependencies"] {
            for (name, version) in snapshots[k.as_str()][section].as_hash().into_iter().flatten() {
                if let (Some(name), Some(version)) = (name.as_str(), version.as_str()) {
                    keys.push(key(name, version));
                }
            }
        }
    }
    Ok(seen)
}

/// The names whose locked entry was added, removed or changed between two closures.
pub(crate) fn moved(before: &BTreeSet<String>, after: &BTreeSet<String>) -> Vec<String> {
    before.symmetric_difference(after).map(|key| snapshot_name(key).to_string()).collect::<BTreeSet<_>>().into_iter().collect()
}

/// The workspace directories the importer `top` of a lock file links to, itself included and links of links too,
/// dev dependencies as well (a source the bundle might read is better counted than missed).
pub fn linked_dirs(lock: &str, top: &str) -> Result<BTreeSet<String>, String> {
    let doc = YamlLoader::load_from_str(lock).map_err(|e| e.to_string())?;
    let importers = &doc.first().unwrap_or(&Yaml::Null)["importers"];
    let (mut seen, mut todo) = (BTreeSet::new(), vec![top.to_string()]);
    while let Some(dir) = todo.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        for section in ["dependencies", "devDependencies", "optionalDependencies"] {
            for (_, entry) in importers[dir.as_str()][section].as_hash().into_iter().flatten() {
                if let Some(link) = entry["version"].as_str().and_then(|v| v.strip_prefix("link:")) {
                    todo.push(normalize(&Path::new(&dir).join(link)));
                }
            }
        }
    }
    Ok(seen)
}

/// `@scope/name@1.2.3(peer@1)` -> `@scope/name`.
fn snapshot_name(key: &str) -> &str {
    let from = usize::from(key.starts_with('@'));
    key[from..].find('@').map_or(key, |i| &key[..from + i])
}

/// A snapshot key; an alias (`string-width-cjs: string-width@4.2.3`) names its target itself.
fn key(name: &str, version: &str) -> String {
    if version.chars().next().is_some_and(|c| c.is_ascii_digit()) { format!("{name}@{version}") } else { version.to_string() }
}

fn normalize(path: &Path) -> String {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = "
importers:
  app:
    dependencies:
      '@lib/ui':
        specifier: workspace:*
        version: link:../libs/ui
      react:
        specifier: ^19
        version: 19.2.3
    devDependencies:
      babel-preset:
        specifier: ^1
        version: 1.0.0
  libs/ui:
    dependencies:
      sonner:
        specifier: ^0.26
        version: 0.26.4(patch_hash=aaa)(react@19.2.3)
    devDependencies:
      eslint:
        specifier: ^9
        version: 9.0.0
  cli:
    devDependencies:
      vitest:
        specifier: ^3
        version: 3.0.0
snapshots:
  react@19.2.3: {}
  babel-preset@1.0.0:
    dependencies:
      helper: 2.0.0
  helper@2.0.0: {}
  sonner@0.26.4(patch_hash=aaa)(react@19.2.3):
    dependencies:
      react: 19.2.3
  eslint@9.0.0: {}
  vitest@3.0.0: {}
";

    fn app(lock: &str) -> BTreeSet<String> {
        closure(lock, "app").unwrap()
    }

    #[test]
    fn an_app_reaches_its_own_dev_tools_and_its_libraries_runtime_packages_only() {
        // Given an app linking a library, When its closure is taken, Then it has its dev preset, the library's patched
        // package and their dependencies, and neither the library's nor another importer's dev tools
        assert_eq!(app(LOCK), ["babel-preset@1.0.0", "helper@2.0.0", "react@19.2.3", "sonner@0.26.4(patch_hash=aaa)(react@19.2.3)"].map(String::from).into());
        // And the folders it links to are itself and the library
        assert_eq!(linked_dirs(LOCK, "app").unwrap(), ["app", "libs/ui"].map(String::from).into());
    }

    #[test]
    fn a_new_patch_or_version_in_the_closure_moves_and_an_unrelated_bump_does_not() {
        // Given a lock file
        let before = app(LOCK);
        // When the library's package is patched anew, Then that package moved
        assert_eq!(moved(&before, &app(&LOCK.replace("patch_hash=aaa", "patch_hash=bbb"))), ["sonner"]);
        // When another importer's dev tool moves, Then nothing did
        assert!(moved(&before, &app(&LOCK.replace("version: 3.0.0", "version: 3.1.0").replace("vitest@3.0.0", "vitest@3.1.0"))).is_empty());
        assert_eq!(snapshot_name("@scope/name@1.0.0(peer@2)"), "@scope/name");
    }
}
