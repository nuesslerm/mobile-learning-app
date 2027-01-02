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

#[test]
fn confirmation_needs_distinct_wins_and_complete_evidence() {
    // Given one registered window with two families, one revision and an independent reviewer
    let mut study: Value = serde_json::from_str(include_str!(
        "../../../../docs/plans/rca-reader/benchmarks/held.json"
    ))
    .unwrap();
    let decide = |data: &Value| {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("evidence.json");
        std::fs::write(&file, data.to_string()).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_rca"))
            .args(["rca", "experiment", "confirm", file.to_str().unwrap()])
            .output()
            .unwrap();
        let result = serde_json::from_slice::<Value>(&out.stdout).unwrap();
        assert_eq!(result["ok"], true, "{result}");
        result["decision"].as_str().unwrap().to_string()
    };
    // When either baseline timed out, then the original study cannot authorize a change
    assert_eq!(decide(&study), "retain");
    for p in study["pairs"].as_array_mut().unwrap() {
        for side in ["before", "after"] {
            let r = &mut p[side];
            for v in r["score"].as_object_mut().unwrap().values_mut() {
                *v = json!(true);
            }
            for v in r["checks"].as_array_mut().unwrap() {
                *v = json!(true);
            }
            r["usableMs"] = json!(if side == "before" { 8000 } else { 9600 });
            r["completionMs"] = json!(if side == "before" { 16000 } else { 19200 });
        }
        p["before"]["score"]["beginner"] = json!(false);
    }
    // When comprehension improves twice, then exactly 20% slower on both medians passes
    assert_eq!(decide(&study), "promote");
    let changed = |base: &Value, field: &str, value: Value| {
        let mut data = base.clone();
        for p in data["pairs"].as_array_mut().unwrap() {
            p["after"][field] = value.clone();
        }
        decide(&data)
    };
    for (field, v) in [("usableMs", 9601), ("completionMs", 19201)] {
        assert_eq!(changed(&study, field, json!(v)), "retain");
    }
    for field in ["recorded", "reused", "disputed"] {
        assert_eq!(changed(&study, field, json!(true)), "retain");
    }
    assert_eq!(changed(&study, "target", json!("different")), "retain");
    assert_eq!(changed(&study, "phase", json!("tuning")), "retain");
    let mut one = study.clone();
    one["pairs"][2]["before"]["score"]["beginner"] = json!(true);
    assert_eq!(decide(&one), "retain");
    // When any requirement regresses or lacks a score, then other gains cannot compensate
    for field in [
        "correctness",
        "generated",
        "structure",
        "beginner",
        "consistency",
        "preserved",
        "applied",
        "focused",
    ] {
        let mut bad = study.clone();
        bad["pairs"][1]["after"]["score"][field] = json!(false);
        assert_eq!(decide(&bad), "retain");
    }
    let mut unknown = study.clone();
    unknown["pairs"][1]["before"]["score"]["beginner"] = Value::Null;
    assert_eq!(decide(&unknown), "retain");
    // When entering the absolute boundaries, then all three caps are inclusive and independent
    for p in study["pairs"].as_array_mut().unwrap() {
        p["before"]["usableMs"] = json!(11000);
        p["before"]["completionMs"] = json!(21000);
        p["after"]["usableMs"] = json!(10000);
        p["after"]["completionMs"] = json!(20000);
    }
    study["pairs"][0]["after"]["completionMs"] = json!(45000);
    assert_eq!(decide(&study), "promote");
    assert_eq!(changed(&study, "completionMs", json!(20001)), "retain");
    assert_eq!(changed(&study, "usableMs", json!(10001)), "retain");
    study["pairs"][0]["after"]["completionMs"] = json!(45001);
    assert_eq!(decide(&study), "retain");
    // When all quality scores tie, then 10% faster qualifies only without another slowdown
    for p in study["pairs"].as_array_mut().unwrap() {
        p["before"]["score"]["beginner"] = json!(true);
        p["after"]["usableMs"] = json!(9900);
        p["after"]["completionMs"] = json!(20000);
    }
    assert_eq!(decide(&study), "promote");
    assert_eq!(changed(&study, "usableMs", json!(9901)), "retain");
    assert_eq!(changed(&study, "completionMs", json!(21001)), "retain");
}
