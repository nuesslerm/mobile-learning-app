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
    assert_eq!(
        plan["candidates"]["C"]["stages"][1]["subscription"],
        "claude"
    );
    assert!(plan["families"][8].get("checks").is_none());
    assert_eq!(plan["digest"], register(&[])["digest"]);
    // Given a missing private input, when validating the captures, then refuse the registration.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(register(&[empty.path().to_str().unwrap()])["ok"], false);
}

#[test]
#[cfg(target_os = "macos")]
fn working_days_cross_two_weekends_before_ten_days() {
    // Given a Friday start and the registered calendar evaluator
    let families: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../docs/plans/rca-reader/benchmarks/families.json"
    ))
    .unwrap();
    let task = families.iter().find(|f| f["id"] == "weekday").unwrap();
    let study = tempfile::tempdir().unwrap();
    let trials = study.path().join("trials");
    std::fs::create_dir(&trials).unwrap();
    for (count, day, detected) in [(5, 7, false), (6, 10, true)] {
        let id = format!("{count:064x}");
        let code = format!("from datetime import date\ndef check(advance):\n  assert advance(date(2024,5,31),{count}) == date(2024,6,{day})");
        let answer = json!({"id":id,"recorded":false,"spec":{"case":"weekday"},
            "history":[task["history"][0]["input"]],"checked":{"code":code}});
        std::fs::write(trials.join(format!("{id}.json")), answer.to_string()).unwrap();
        // When scoring a correct assertion for the fifth or sixth working day
        let result = Command::new(env!("CARGO_BIN_EXE_rca"))
            .args(["rca", "experiment", "score"])
            .arg(study.path())
            .arg(id)
            .output()
            .unwrap();
        let data: Value = serde_json::from_slice(&result.stdout).unwrap();
        // Then only the sixth crosses a second weekend and rejects the defective implementation.
        assert_eq!(data["checks"]["reference"], true, "{data}");
        assert_eq!(data["checks"]["multi-week"], detected);
        assert_eq!(data["live"], 0);
    }
}

#[test]
fn rejects_changed_held_out_checks_before_execution() {
    // Given a real registered history and a substituted private checker
    let families: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../docs/plans/rca-reader/benchmarks/families.json"
    ))
    .unwrap();
    let task = families.iter().find(|f| f["id"] == "seal-a").unwrap();
    let study = tempfile::tempdir().unwrap();
    let root = study.path();
    let key = "a".repeat(64);
    let trial = json!({"id":key,"recorded":false,"spec":{"case":"seal-a","phase":"verification"},
        "history":[task["history"][0]["input"]]});
    std::fs::create_dir(root.join("trials")).unwrap();
    std::fs::create_dir(root.join("sealed")).unwrap();
    std::fs::write(root.join(format!("trials/{key}.json")), trial.to_string()).unwrap();
    std::fs::write(root.join("sealed/seal-a.json"), "{}").unwrap();
    // When scoring the submitted trial
    let output = Command::new(env!("CARGO_BIN_EXE_rca"))
        .args(["rca", "experiment", "score", root.to_str().unwrap(), &key])
        .output()
        .unwrap();
    // Then reject the checker without running a program or persisting a score
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["error"], "verification changed");
    assert!(!root.join("scores").exists());
}
