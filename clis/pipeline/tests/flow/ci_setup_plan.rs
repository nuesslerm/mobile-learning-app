//! `wf ci plan setup` through the built binary: the build engine's scripts and the shared store are doubles, the plan of every test is the real one.
use super::pipeline::Workspace;
use crate::support::{last_json, MockReply, MockServer, RunResult};
use serde_json::{json, Value};

/// The project graph `nx graph --print` answers: a check and a flow test of one package, a check of another.
const PRINTED: &str = r#"[ "$1" = graph ] || exit 1
printf '%s' '{"graph":{"nodes":{
"ws":{"name":"ws","data":{"root":".","targets":{}}},
"app":{"name":"app","data":{"root":"frontend/app","targets":{"typecheck":{"metadata":{"tags":["on:node","run:checks"]}},"test:flow":{"metadata":{"tags":["on:node","run:flow"]}}}}},
"lib":{"name":"lib","data":{"root":"libraries/lib","targets":{"typecheck":{"metadata":{"tags":["on:node","run:checks"]}}}}}},"dependencies":{}}}'"#;

fn workspace() -> Workspace {
    let w = Workspace::bare("wf-ci-setup-");
    w.stub("nx", PRINTED);
    w.write("repo/package.json", r#"{"name":"ws"}"#);
    w.write("repo/libraries/lib/package.json", r#"{"name":"lib","scripts":{"typecheck":"tsc"}}"#);
    w.write("repo/frontend/app/package.json", r#"{"name":"app","scripts":{"typecheck":"tsc","test:flow":"vitest"}}"#);
    let target = |id: &str, hash: &str| json!({"id": id, "package": id.split(':').next(), "dir": "", "kind": "test", "files": [], "hash": hash});
    let graph = json!({"files": [], "targets": [target("app:typecheck", "11"), target("app:test:flow", "22"), target("lib:typecheck", "33")]});
    w.write("repo/tooling/nx/graph.ts", &format!("console.log({:?});", graph.to_string()));
    w.git(&["init", "-q"]);
    w.commit("one");
    w
}

struct Planned {
    result: RunResult,
    plan: Value,
    outputs: String,
}

fn setup(w: &Workspace, store: &MockServer) -> Planned {
    let (plan, outputs, weights) = (w.path("plan.json"), w.path("gh-output"), w.path("weights.json"));
    w.write("weights.json", &json!({"schema": 2, "lanes": {"node-checks": {"default": 20, "units": {}}, "node-flow": {"default": 20, "units": {}}}}).to_string());
    let result = w.wf(
        &["ci", "plan", "setup", "--graph-file", &w.path("graph.json"), "--plan-file", &plan, "--github-output"],
        &[
            ("GITHUB_OUTPUT", outputs.clone()),
            ("WF_SHARD_WEIGHTS_FILE", weights),
            ("WF_CACHE_DEFAULT", "blob".into()),
            ("BUILD_CACHE_READ_PAR_URL", format!("http://127.0.0.1:{}/", store.port)),
        ],
    );
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    Planned { plan: serde_json::from_str(&read(&plan)).unwrap_or(Value::Null), outputs: read(&outputs), result }
}

fn planned(plan: &Value) -> Vec<String> {
    plan["tests"].as_array().unwrap().iter().map(|test| format!("{} {}", test["nxTask"].as_str().unwrap(), test["hash"].as_str().unwrap())).collect()
}

#[test]
fn given_targets_that_passed_with_the_same_inputs_when_a_run_is_planned_then_only_the_others_get_a_job() {
    // Given a shared store that holds a pass of both checks and none of the flow test
    let w = workspace();
    let store = MockServer::start(None);
    store.routes(&[("HEAD /nx/g0/11", MockReply::text(200, "")), ("HEAD /nx/g0/33", MockReply::text(200, ""))]);
    // When the run is planned
    let Planned { result, plan, outputs } = setup(&w, &store);
    // Then the plan holds the flow test with its hash, names what passed, and only the flow lane has a job
    assert_eq!(result.exit_code, 0, "{}{}", result.stdout, result.stderr);
    assert_eq!(planned(&plan), ["app:test:flow 22"]);
    assert_eq!((&plan["saved"], &plan["tests"][0]["why"]), (&json!(["app:typecheck", "lib:typecheck"]), &json!(["no saved pass of these inputs"])));
    assert!(outputs.contains("node-flow=true\nnode_flow_count=1\n") && outputs.contains("node-checks=false\nnode_checks_count=0\n"), "{outputs}");
}

#[test]
fn given_a_store_that_is_down_when_a_run_is_planned_then_planning_fails_and_no_plan_is_left() {
    // Given a shared store that answers every question with an error
    let w = workspace();
    let store = MockServer::start(None);
    store.queue(vec![MockReply::text(503, "down")], true);
    // When the run is planned
    let Planned { result, plan, outputs } = setup(&w, &store);
    // Then it fails instead of running everything
    assert_eq!((result.exit_code, last_json(&result)["ok"].clone(), plan, outputs.as_str()), (1, json!(false), Value::Null, ""), "{}{}", result.stdout, result.stderr);
}
