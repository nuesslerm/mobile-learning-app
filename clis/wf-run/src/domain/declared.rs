use super::{Graph, Kind, Target};
use std::collections::BTreeSet;

/// What a check or a test has to say about itself: whether CI runs it, what a machine needs for it, what it reads and its language.
/// Without one of these CI would skip it, start it on a machine that cannot run it, or replay a pass that no longer holds.
fn missing(target: &Target) -> Vec<String> {
    let ci = target.suite.is_some();
    let unnamed = target.everywhere.iter().map(|pattern| format!("a named input for {pattern}, which searches the whole repository"));
    [
        (ci == target.local.is_some(), "either `suite` (CI runs it) or `local` (why CI does not)"),
        (ci && target.tools.is_none(), "`tools`, an empty list when it needs none"),
        (ci && !target.tags.iter().any(|tag| tag.starts_with("language:")), "a `language:` tag"),
        (!target.inputs, "`inputs`"),
        (target.files.is_empty(), "inputs that match a file"),
    ]
    .into_iter()
    .filter(|(missing, _)| *missing)
    .map(|(_, what)| what.to_string())
    .chain(unnamed)
    .collect()
}

/// A lint that reads none of its package's own files, as a wrong pattern leaves it: it would replay its pass for ever.
fn blind(target: &Target, files: &[String]) -> bool {
    let inside = format!("{}/", target.dir);
    target.suite.as_deref() == Some("lint") && target.dir != "." && !target.files.iter().any(|at| files.get(*at as usize).is_some_and(|file| file.starts_with(&inside)))
}

/// The packages with tests of their own that nothing lints. An end-to-end test is a script the lint of the whole repository reads.
fn unlinted(graph: &Graph) -> Vec<String> {
    let having = |suites: &[&str]| -> BTreeSet<&str> {
        graph.targets.iter().filter(|target| target.suite.as_deref().is_some_and(|suite| suites.contains(&suite))).map(|target| target.package.as_str()).collect()
    };
    having(&["unit", "flow", "integration"]).difference(&having(&["lint"])).map(|package| format!("{package} has tests and lacks a lint")).collect()
}

/// The targets, builds too, that name files of a package inside their own folder as their own: a change to those would never run them again.
fn unseen(graph: &Graph) -> impl Iterator<Item = String> + '_ {
    graph
        .targets
        .iter()
        .filter(|target| !target.nested.is_empty())
        .map(|target| format!("{} reads {}, which another package owns, so it matches nothing: start it with {{workspaceRoot}}", target.id, target.nested.join(" and ")))
}

/// Every check and test has to declare what it is and what it reads, and a package with tests has to be linted. The error names each fault.
pub fn declared(graph: &Graph) -> Result<(), String> {
    let faults: Vec<String> = graph
        .targets
        .iter()
        .filter(|target| matches!(target.kind, Kind::Check | Kind::Test))
        .filter_map(|target| {
            let mut missing = missing(target);
            if blind(target, &graph.files) {
                missing.push(format!("a file of {} among its inputs", target.dir));
            }
            (!missing.is_empty()).then(|| format!("{} lacks {}", target.id, missing.join(" and ")))
        })
        .chain(unlinted(graph))
        .chain(unseen(graph))
        .collect();
    if faults.is_empty() {
        Ok(())
    } else {
        Err(format!("targets are not fully declared: {}", faults.join("; ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn lint(package: &str, file: u32) -> Value {
        json!({"id": format!("{package}:lint"), "package": package, "dir": package, "kind": "check", "files": [file], "inputs": true, "suite": "lint", "tools": [], "tags": ["language:rust"]})
    }

    /// A fully declared flow test with `more` on top, beside the lint of its package.
    fn check(more: Value) -> Result<(), String> {
        let mut target = json!({"id": "a:flow", "package": "a", "dir": "a", "kind": "test", "files": [0], "inputs": true, "suite": "flow", "tools": [], "tags": ["language:rust"]});
        target.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        declared(&serde_json::from_value(json!({"files": ["a/a.rs"], "targets": [target, lint("a", 0)]})).unwrap())
    }

    #[test]
    fn given_targets_that_say_everything_when_checked_then_they_pass() {
        // Given a test CI runs, one it does not run and says why, and a build, which only runs for something else
        // When each is checked, then none is refused
        for more in [
            json!({}),
            json!({"suite": null, "local": "a part of the flow tests", "tools": null, "tags": []}),
            json!({"kind": "build", "suite": null, "tools": null, "tags": [], "inputs": false}),
            json!({"everywhere": [], "nested": []}),
        ] {
            assert_eq!(check(more.clone()), Ok(()), "{more}");
        }
    }

    #[test]
    fn given_a_target_that_leaves_something_out_when_checked_then_the_error_names_it_and_what_is_missing() {
        // Given a test that leaves out one thing at a time
        let left_out = [
            (json!({"suite": null}), "either `suite`"),
            (json!({"local": "slow"}), "either `suite`"),
            (json!({"tools": null}), "`tools`"),
            (json!({"tags": ["package:a"]}), "a `language:` tag"),
            (json!({"inputs": false}), "`inputs`"),
            (json!({"files": []}), "inputs that match a file"),
            (json!({"everywhere": ["{workspaceRoot}/**/package.json"]}), "a named input for {workspaceRoot}/**/package.json"),
        ];
        for (more, what) in left_out {
            // When it is checked, then the error names the test and that thing
            let error = check(more).unwrap_err();
            assert!(error.contains(&format!("a:flow lacks {what}")), "{error}");
        }
    }

    #[test]
    fn given_a_target_that_reads_a_package_inside_its_folder_as_its_own_when_checked_then_the_error_names_the_pattern() {
        // Given a test and a build with such a pattern
        for kind in ["test", "build"] {
            // When it is checked, then the error names the pattern and what to write
            let error = check(json!({"kind": kind, "nested": ["{projectRoot}/b/**"]})).unwrap_err();
            assert_eq!(error, "targets are not fully declared: a:flow reads {projectRoot}/b/**, which another package owns, so it matches nothing: start it with {workspaceRoot}");
        }
    }

    #[test]
    fn given_a_package_nothing_lints_or_a_lint_that_reads_nothing_of_it_when_checked_then_the_error_names_the_package() {
        // Given a unit-tested package without a lint, an end-to-end test without one, and a lint whose only input is another package's file
        let test = |package: &str, suite: &str| json!({"id": format!("{package}:{suite}"), "package": package, "dir": package, "kind": "test", "files": [0], "inputs": true, "suite": suite, "tools": [], "tags": ["language:rust"]});
        let graph = json!({"files": ["a/a.rs"], "targets": [test("a", "unit"), test("journey", "e2e"), test("b", "flow"), lint("b", 0)]});

        // When they are checked
        let error = declared(&serde_json::from_value(graph).unwrap()).unwrap_err();

        // Then the first package and the blind lint are named, and the end-to-end test needs no lint of its own
        assert_eq!(error, "targets are not fully declared: b:lint lacks a file of b among its inputs; a has tests and lacks a lint");
    }
}
