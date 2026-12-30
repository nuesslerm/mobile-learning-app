use super::{Graph, Kind, Target};
use std::collections::BTreeSet;

pub struct Selected<'a> {
    pub target: &'a Target,
    /// The changed files it reads; empty when its package was asked for by name.
    pub reads: Vec<&'a str>,
}

/// A target CI does not run is a part of another one or needs a person, so it is not run beside the others.
fn wanted(target: &Target, kind: Option<Kind>) -> bool {
    if target.local.is_some() {
        return false;
    }
    match kind {
        Some(kind) => target.kind == kind,
        None => matches!(target.kind, Kind::Check | Kind::Test),
    }
}

/// `crate-pipeline`, `@feature/coding-agent` and `feature-reader` without what the engine or npm puts before the name.
fn short(package: &str) -> &str {
    let name = package.rsplit('/').next().unwrap_or(package);
    name.strip_prefix("crate-").or_else(|| name.strip_prefix("feature-")).unwrap_or(name)
}

/// The targets of the package called `name`: its full name, its folder, or its short name when only one package has it.
pub fn of_package<'a>(graph: &'a Graph, name: &str, kind: Option<Kind>) -> Result<Vec<Selected<'a>>, String> {
    let name = name.trim_end_matches('/');
    let named = |matches: &dyn Fn(&Target) -> bool| graph.targets.iter().filter(|t| matches(t)).map(|t| t.package.as_str()).collect::<BTreeSet<_>>();
    let exact = named(&|t| t.package == name || t.dir == name);
    let packages = if exact.is_empty() { named(&|t| short(&t.package) == name) } else { exact };
    let list = |names: BTreeSet<&str>| names.into_iter().take(8).collect::<Vec<_>>().join(", ");
    match packages.len() {
        0 => {
            let near = list(named(&|t| t.package.contains(name) || t.dir.contains(name)));
            return Err(if near.is_empty() { format!("no package is called {name}") } else { format!("no package is called {name}; close: {near}") });
        }
        1 => {}
        _ => return Err(format!("{name} is more than one package: {}", list(packages))),
    }
    Ok(graph.targets.iter().filter(|t| packages.contains(t.package.as_str()) && wanted(t, kind)).map(|target| Selected { target, reads: Vec::new() }).collect())
}

const NPM_LOCK: &str = "pnpm-lock.yaml";

/// The targets that read one of the changed files. A Cargo lock file is read through a command that names it, the npm lock file through the packages.
pub fn changed<'a>(graph: &'a Graph, files: &'a [String], kind: Option<Kind>) -> Vec<Selected<'a>> {
    let at: std::collections::BTreeMap<u32, &str> = files.iter().filter_map(|file| Some((u32::try_from(graph.files.iter().position(|f| f == file)?).ok()?, file.as_str()))).collect();
    let through = |target: &Target, file: &str| target.runtime.iter().any(|command| command.split_whitespace().any(|word| word == file)) || (file == NPM_LOCK && !target.packages.is_empty());
    graph
        .targets
        .iter()
        .filter(|target| wanted(target, kind))
        .filter_map(|target| {
            let mut reads: BTreeSet<&str> = target.files.iter().filter_map(|position| at.get(position).copied()).collect();
            reads.extend(files.iter().map(String::as_str).filter(|file| through(target, file)));
            (!reads.is_empty()).then(|| Selected { target, reads: reads.into_iter().collect() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(package: &str, dir: &str, name: &str, kind: Kind, files: &[u32]) -> Target {
        Target { id: format!("{package}:{name}"), everywhere: Vec::new(), deployment: None, package: package.into(), dir: dir.into(), kind, files: files.to_vec(), packages: vec![], runtime: vec![], hash: String::new(), suite: None, local: None, inputs: true, tags: vec![], machine: "linux".into(), tools: None, after: None, alone: false, saved: false }
    }

    fn graph() -> Graph {
        let mut lint = target("@feature/reader", "app/reader", "lint", Kind::Check, &[0]);
        lint.packages = vec![3];
        let mut flow = target("crate-cli", "clis/cli", "cargo-flow", Kind::Test, &[1]);
        flow.runtime = vec!["node slice.ts clis/Cargo.lock cli".into()];
        Graph {
            files: vec!["app/reader/a.ts".into(), "clis/cli/src/lib.rs".into()],
            targets: vec![lint, flow, target("crate-cli", "clis/cli", "cargo-build", Kind::Build, &[1]), target("crate-reader", "clis/reader", "cargo-unit", Kind::Test, &[])],
        }
    }

    fn ids(selected: &[Selected<'_>]) -> Vec<String> {
        selected.iter().map(|s| s.target.id.clone()).collect()
    }

    #[test]
    fn given_a_package_when_named_in_full_by_folder_or_in_short_then_its_checks_and_tests_are_selected() {
        // Given a graph with one package called cli
        let graph = graph();
        // When it is asked for by each of its names, then builds are left out unless asked for
        for name in ["crate-cli", "clis/cli", "clis/cli/", "cli"] {
            assert_eq!(ids(&of_package(&graph, name, None).unwrap()), ["crate-cli:cargo-flow"], "{name}");
        }
        assert_eq!(ids(&of_package(&graph, "cli", Some(Kind::Build)).unwrap()), ["crate-cli:cargo-build"]);
    }

    #[test]
    fn given_a_name_no_package_or_two_packages_have_when_asked_for_then_the_error_lists_what_was_meant() {
        // Given two packages with the short name reader, when a short or partial name is asked for
        let graph = graph();
        // Then the candidates are named
        assert_eq!(of_package(&graph, "reader", None).err().unwrap(), "reader is more than one package: @feature/reader, crate-reader");
        assert_eq!(of_package(&graph, "read", None).err().unwrap(), "no package is called read; close: @feature/reader, crate-reader");
        assert_eq!(of_package(&graph, "nothing", None).err().unwrap(), "no package is called nothing");
    }

    #[test]
    fn given_changed_files_when_selected_then_only_their_readers_are_and_a_lock_file_counts_for_who_reads_it() {
        // Given a source file, both lock files and a file nothing reads
        let graph = graph();
        let select = |files: &[&str]| {
            let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
            changed(&graph, &files, None).iter().map(|s| (s.target.id.clone(), s.reads.join(","))).collect::<Vec<_>>()
        };
        // When each changes, then its readers are selected with the reason
        assert_eq!(select(&["app/reader/a.ts"]), [("@feature/reader:lint".to_string(), "app/reader/a.ts".to_string())]);
        assert_eq!(select(&["pnpm-lock.yaml"]), [("@feature/reader:lint".to_string(), "pnpm-lock.yaml".to_string())]);
        assert_eq!(select(&["clis/Cargo.lock"]), [("crate-cli:cargo-flow".to_string(), "clis/Cargo.lock".to_string())]);
        assert!(select(&["README.md"]).is_empty());
    }
}
