//! `wf test deployed [<package>...]`: runs the tests that look at what is deployed. The build engine builds them (a saved build is replayed); the
//! tests themselves run every time, each told which commit its service should run.
use super::deployment_probe;
use super::e2e_tests::{head_sha, repo};
use super::legs::expected_revisions;
use serde_json::{json, Map, Value};
use std::time::Instant;
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};
use wf_run::{Deployment, Engine, Request};

const SPEC: Spec = Spec { values: &["sha"], positional: Positional::Any, ..Spec::NONE };

fn answer(p: &Parsed) -> Result<Value, String> {
    if std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true") {
        return Err("the deployed services cannot be reached from hosted CI: run it by hand".into());
    }
    let (root, sha) = (repo(), p.val("sha").map_or_else(head_sha, str::to_string));
    let engine = wf_run::open(&root, 4);
    let graph = engine.targets()?;
    let tests: Vec<(&str, &Deployment)> = graph.targets.iter().filter_map(|target| Some((target.id.as_str(), target.deployment.as_ref()?))).collect();
    let known: Vec<&str> = tests.iter().map(|(_, test)| test.owner.as_str()).collect();
    if let Some(stray) = p.positional.iter().find(|name| !known.contains(&name.as_str())) {
        return Err(format!("{stray} has no test of its deployment; these have one: {}", known.join(", ")));
    }
    let tests: Vec<_> = tests.into_iter().filter(|(_, test)| p.positional.is_empty() || p.positional.contains(&test.owner)).collect();

    let owners: Vec<&str> = tests.iter().map(|(_, test)| test.owner.as_str()).collect();
    let expected = expected_revisions(&owners, &sha, &root);
    let revisions: Map<String, Value> = expected.iter().filter_map(|leg| Some((leg["app"].as_str()?.to_string(), leg["commit"].clone()))).collect();
    let revisions = Value::Object(revisions).to_string();

    let ids: Vec<String> = tests.iter().map(|(id, _)| id.to_string()).collect();
    let built = engine.run(Request { ids: &ids, ..Request::default() })?;
    let results: Vec<Value> = tests
        .iter()
        .map(|(id, test)| {
            let started = Instant::now();
            let result = if built.iter().any(|build| build.id == *id && build.passed) { deployment_probe::observe(&root, test, &revisions) } else { Err("it did not build".into()) };
            json!({ "package": test.owner, "ok": result == Ok(true), "seconds": started.elapsed().as_secs(), "error": result.err() })
        })
        .collect();
    Ok(json!({ "ok": results.iter().all(|result| result["ok"] == true), "sha": sha, "tests": results, "expectedRevisions": expected }))
}

pub(crate) fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let answer = answer(&p).unwrap_or_else(|error| json!({ "ok": false, "error": error, "next": "wf test deployed [<package>...]" }));
    println!("{answer}");
    Some(i32::from(answer["ok"] != true))
}
