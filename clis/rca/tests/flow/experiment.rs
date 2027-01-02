use serde_json::{json, Value};
use std::process::Command;

fn run(spec: &Value, ok: bool) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("spec.json");
    std::fs::write(&file, spec.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rca"))
        .args(["rca", "experiment", "plan"])
        .arg(file)
        .output()
        .unwrap();
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.success(), ok, "{result}");
    assert_eq!(result["ok"], ok);
    result
}

fn screen() -> Value {
    serde_json::from_str(include_str!(
        "../../../../backend/remote-chat-agent/service-core/experiments/screen.json"
    ))
    .unwrap()
}

#[test]
fn matched_settings() {
    // Given a fixed screening specification
    let mut spec = screen();
    // When resolved twice, then the candidate identities and work estimates are stable
    let plan = run(&spec, true);
    assert_eq!(plan, run(&spec, true));
    assert_eq!(plan["candidates"].as_array().unwrap().len(), 9);
    assert_eq!(plan["estimate"]["maximumCalls"], 36);
    assert_eq!(plan["estimate"]["subscriptions"]["codex"]["calls"], 24);
    spec["models"][0]["repetitions"] = json!(2);
    spec["pipeline"] = json!("checked");
    let plan = run(&spec, true);
    assert_eq!(plan["estimate"]["maximumCalls"], 144);
    assert_eq!(
        plan["candidates"][0]["stages"][2]["depends"],
        json!(["solution", "explanation"])
    );
}

#[test]
fn invalid_inputs() {
    // Given the same spec with bad references, a cycle or an unsupported setting
    let mut graph = run(&screen(), true)["candidates"][0]["stages"].clone();
    let stage = &mut graph[0];
    stage.as_object_mut().unwrap().remove("revision");
    stage.as_object_mut().unwrap().remove("subscription");
    for (path, value) in [
        ("/models/0/reasoning", json!(["auto"])),
        ("/models/0/inputs", json!(["video"])),
        ("/models/0/model", json!("unknown")),
        ("/cases", json!(["bogus"])),
        ("/pipeline", json!("missing")),
    ] {
        let mut bad = screen();
        *bad.pointer_mut(path).unwrap() = value;
        // When planned, then each fails with an actionable diagnostic before dispatch
        assert!(run(&bad, false)["error"].is_string());
    }
    for (key, value) in [
        ("depends", json!(["answer"])),
        ("depends", json!(["missing"])),
        ("prompt", json!("answer@2")),
    ] {
        let mut bad = screen();
        bad["pipeline"] = graph.clone();
        bad["pipeline"][0][key] = value;
        assert!(run(&bad, false)["error"].is_string());
    }
}

#[test]
fn registered_reader_window() {
    // Given new Reader families with sealed verification material
    let register = |extra: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rca"))
            .args(["rca", "experiment", "register"])
            .args(extra)
            .output()
            .unwrap();
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    // When preparing the campaign without provider access
    let plan = register(&[]);
    // Then every step counts all stages, verification is reserved and no holdout text is published.
    assert_eq!(plan["ok"], true, "{plan}");
    assert_eq!(plan["live"], 0);
    assert_eq!(plan["calls"]["architecture"], 20);
    assert_eq!(plan["calls"]["reserved"], 19);
    assert_eq!(plan["families"].as_array().unwrap().len(), 10);
    assert_eq!(plan["candidates"]["C"]["stages"][1]["subscription"], "claude");
    assert!(plan["families"][8].get("checks").is_none());
    assert_eq!(plan["digest"], register(&[])["digest"]);
    // Given a missing private input, when validating the captures, then refuse the registration.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(register(&[empty.path().to_str().unwrap()])["ok"], false);
}
