use crate::support::{json, mimic};

#[test]
fn given_shipped_registrations_when_scanning_a_cassette_then_only_operations_and_outcomes_are_reported() {
    // Given an unpacked Orca bundle and serial RPC calls.
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("orcad-server.js");
    std::fs::write(&bundle, r#"let launch = "agent.launch"; const methods = [{name:"workspace.list", requires:[], handler:read}, {name:launch, permission:"workspace", handler:start}]; const saveMethods = {begin:"files.saveBegin"}; const extra = [{name:saveMethods.begin, permission:"workspace", handler:save}]; const label = {name:"internal.logging"};"#).unwrap();
    let cassette = dir.path().join("interactions.jsonl");
    let row = json!({"op":"script","steps":[
        {"dir":"c2s","payload":{"method":"workspace.list","params":{"note":"private-payload"}}},
        {"dir":"s2c","payload":{"ok":true}},
        {"dir":"c2s","payload":{"method":"workspace.list","params":{}}},
        {"dir":"s2c","payload":{"ok":false}},
        {"dir":"c2s","payload":{"method":"workspace.unknown","params":{}}}
    ]});
    std::fs::write(&cassette, format!("{row}\n")).unwrap();

    // When the release scan reads both artifacts.
    let run = mimic(&["scan-release", "--app", "orca", "--artifact", bundle.to_str().unwrap(), "--interactions", cassette.to_str().unwrap()], &[]);

    // Then only registered operations are inventoried and calls are matched to replies.
    assert_eq!(run.code, 0, "{:?} {}", run.json, run.stderr);
    assert_eq!(run.json["schema"], "mimic-release-scan/1");
    assert_eq!(run.json["operations"].as_array().unwrap().len(), 3);
    assert_eq!(run.json["operations"][1]["name"], "files.saveBegin");
    assert_eq!(run.json["operations"][2]["name"], "workspace.list");
    assert_eq!(run.json["operations"][2]["observed"], json!({"requests":2,"successfulReplies":1,"errorReplies":1,"unanswered":0}));
    assert_eq!(run.json["observedWithoutOperation"][0]["name"], "workspace.unknown");
    assert_eq!(run.json["observedWithoutOperation"][0]["observed"]["unanswered"], 1);
    assert!(!run.json.to_string().contains("private-payload"));
}

#[test]
fn given_t3_rpc_tables_when_scanning_interleaved_replies_then_ids_match_each_exit() {
    // Given named operations and two requests that complete out of order.
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("bin.mjs");
    std::fs::write(&bundle, r#"const WS_METHODS = {status:"subscribeVcsStatus", get:"projects.list"}; const ORCHESTRATION_V2_WS_METHODS = {dispatch:"orchestration.dispatchCommand"};"#).unwrap();
    let cassette = dir.path().join("interactions.jsonl");
    let row = json!({"op":"script","steps":[
        {"dir":"c2s","payload":{"_tag":"Request", "id":"a","tag":"subscribeVcsStatus"}},
        {"dir":"c2s","payload":{"_tag":"Request", "id":"b","tag":"projects.list"}},
        {"dir":"s2c","payload":{"_tag":"Exit", "requestId":"b","exit":{"_tag":"Failure"}}},
        {"dir":"s2c","payload":{"_tag":"Exit", "requestId":"a","exit":{"_tag":"Success"}}}
    ]});
    std::fs::write(&cassette, format!("{row}\n")).unwrap();

    // When the scan reads the artifact and more than one recording.
    let run = mimic(&["scan-release", "--app", "t3", "--artifact", bundle.to_str().unwrap(), "--interactions", cassette.to_str().unwrap(), "--interactions", cassette.to_str().unwrap()], &[]);

    // Then each outcome attaches to its request and duplicates are counted across recordings.
    assert_eq!(run.code, 0, "{:?} {}", run.json, run.stderr);
    assert_eq!(run.json["counts"], json!({"defined":3,"observed":2,"observedWithoutOperation":0}));
    assert_eq!(run.json["operations"][1]["observed"]["errorReplies"], 2);
    assert_eq!(run.json["operations"][2]["observed"]["successfulReplies"], 2);
}
