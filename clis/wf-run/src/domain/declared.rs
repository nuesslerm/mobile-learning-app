use super::{Graph, Kind, Target};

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

/// Every check and test has to declare what it is and what it reads. The error names each one that does not, and what it leaves out.
pub fn declared(graph: &Graph) -> Result<(), String> {
    let faults: Vec<String> = graph
        .targets
        .iter()
        .filter(|target| matches!(target.kind, Kind::Check | Kind::Test))
        .filter_map(|target| Some((target, missing(target))).filter(|(_, missing)| !missing.is_empty()))
        .map(|(target, missing)| format!("{} lacks {}", target.id, missing.join(" and ")))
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

    /// A fully declared flow test with `more` on top.
    fn check(more: Value) -> Result<(), String> {
        let mut target = json!({"id": "a:flow", "package": "a", "dir": "a", "kind": "test", "files": [0], "inputs": true, "suite": "flow", "tools": [], "tags": ["language:rust"]});
        target.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        declared(&serde_json::from_value(json!({"files": ["a.rs"], "targets": [target]})).unwrap())
    }

    #[test]
    fn given_targets_that_say_everything_when_checked_then_they_pass() {
        // Given a test CI runs, one it does not run and says why, and a build, which only runs for something else
        // When each is checked, then none is refused
        for more in
            [json!({}), json!({"suite": null, "local": "a part of the flow tests", "tools": null, "tags": []}), json!({"kind": "build", "suite": null, "tools": null, "tags": [], "inputs": false}), json!({"everywhere": []})]
        {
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
}
