//! `wf mimic coverage --app t3` over the fixture tree: a miniature T3 Code whose names say whether the phone reaches them (a
//! name with a part starting `reached` does, `unreached` does not), and miniature `t3 serve` tables.
use super::coverage_support::*;

fn reached(name: &str) -> bool {
    name.split('.').any(|part| part.starts_with("reached"))
}

#[test]
fn a_write_scans_the_pinned_reference_and_counts_only_what_the_phone_uses() {
    // Given the fixture with its reference at the pin
    let f = Fixture::at_pin("t3");

    // When the tables are written
    let run = f.run(&[]);

    // Then the scan read the reference and wrote the list and both tables
    assert_eq!(run.code, 0, "{}", run.stdout);
    assert_eq!((run.json["ok"].as_bool(), run.json["source"].as_str()), (Some(true), Some("reference-scan")));
    assert_eq!(run.json["wrote"], json!([f.table("-methods.json"), f.table(".json"), f.table(".md")]));
    // And a row is the phone's exactly when its name says so: test files, `typeof`, unread factory members, unused exports and
    // type unions do not count
    let rows = f.methods();
    let wrong: Vec<&String> = rows.iter().filter(|(_, r)| r["phone"].as_bool() != Some(reached(r["name"].as_str().unwrap()))).map(|(id, _)| id).collect();
    assert!(wrong.is_empty(), "rows whose phone flag contradicts their name: {wrong:?}");
    // And a nested `type` field of a command is no command, and the one streaming RPC is the subscription
    assert!(rows.keys().all(|id| !id.contains("nested")), "{:?}", rows.keys());
    let subscriptions: Vec<&String> = rows.iter().filter(|(_, r)| r["subscription"] == true).map(|(id, _)| id).collect();
    assert_eq!(subscriptions.len(), 1);
    assert_eq!(run.json["counts"]["catalog"]["subscriptions"], 1);
    // And a client indexed by a variable is flagged as a dynamic method name
    let flags = f.json(&f.table("-methods.json"))["flags"].clone();
    assert!(flags["dynamicMethodNames"]["sites"].as_array().unwrap().iter().any(|s| s["method"] == "tag"), "{flags}");
    // And every phone row has a site in the reference
    assert!(rows.values().filter(|r| r["phone"] == true).all(|r| r["sites"][0].as_str().is_some_and(|s| s.contains(".ts"))));
    // And an RPC carries the scope its last scope-table entry names (the server's over the client's guarded one), and no other
    // RPC has one
    let scoped: Vec<(&str, &str)> = rows.values().filter_map(|r| Some((r["name"].as_str()?, r["scope"].as_str()?))).collect();
    assert_eq!(scoped, [("reached.dispatch", "orchestration:operate"), ("reached.probe", "orchestration:read"), ("reached.watch", "orchestration:read"), ("reached.write", "source-control:write")]);

    // When the same tables are checked
    let check = f.run(&["--check"]);
    // Then nothing is stale or open
    assert_eq!((check.code, problems(&check)), (0, vec![]), "{}", check.stdout);
}

#[test]
fn rows_the_mapper_answers_stay_pending_with_their_source_table_named() {
    // Given the fixture's t3 serve tables
    let f = Fixture::at_pin("t3");
    let quoted = |rel: &str| -> Vec<String> { f.text(rel).split('"').skip(1).step_by(2).map(String::from).collect() };
    let mut answered: Vec<String> = quoted("clis/t3-serve/contracts/src/domain/rpc.rs").iter().map(|n| format!("rpc:{n}")).collect();
    answered.extend(quoted("clis/t3-serve/core/src/domain/decider.rs").iter().map(|n| format!("command:{n}")));
    answered.extend(quoted("clis/t3-serve/core/src/domain/command.rs").iter().map(|n| format!("mutation:{n}")));

    // When the tables are written
    assert_eq!(f.run(&[]).code, 0);

    // Then each listed row and the HTTP row its route matches is pending with a note naming where it is answered, and no other
    let rows = f.coverage_rows();
    let history = f.methods().into_values().find(|r| r["path"].as_str().is_some_and(|p| p.ends_with("/history"))).unwrap();
    answered.push(history["id"].as_str().unwrap().to_string());
    let noted: Vec<String> = rows.iter().filter(|(_, r)| r.get("note").is_some()).map(|(id, _)| id.clone()).collect();
    answered.sort();
    assert_eq!(noted, answered);
    for id in &noted {
        let note = rows[id]["note"].as_str().unwrap();
        assert_eq!(rows[id]["state"], "pending", "{id}");
        assert!(note.contains("clis/t3-serve/") && note.contains("no run-bundle evidence yet"), "{id}: {note}");
    }
    assert_eq!(f.json(&f.table(".json"))["summary"]["served"], 0);
}

#[test]
fn a_check_names_unassigned_untargeted_served_and_stale_rows() {
    // Given written tables
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let phone_commands: Vec<String> = f.methods().into_iter().filter(|(id, r)| id.starts_with("command:") && r["phone"] == true).map(|(id, _)| id).collect();

    // When the decisions lose the command milestone and a target, claim a row served, and the markdown is edited by hand
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["milestones"].as_object_mut().unwrap().remove("command:*");
    let dropped = decisions["targets"].as_object().unwrap().keys().find(|k| k.starts_with("command:")).unwrap().clone();
    decisions["targets"].as_object_mut().unwrap().remove(&dropped);
    decisions["decisions"]["rpc:reached.write"] = json!({"state": "served"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    f.write(&f.table(".md"), "edited by hand\n");
    let check = f.run(&["--check"]);

    // Then the check fails naming each problem's rows
    assert_eq!(check.code, 1, "{}", check.stdout);
    let found = problems(&check);
    let rows_of = |rule: &str| found.iter().find(|(r, _)| r == rule).map(|(_, rows)| rows.clone()).unwrap_or_default();
    assert_eq!(rows_of("unassigned"), phone_commands);
    assert_eq!(rows_of("untargeted"), [dropped]);
    assert_eq!(rows_of("served-without-evidence"), ["rpc:reached.write"]);
    assert!(rows_of("stale").contains(&f.table(".md")), "{found:?}");
    assert!(check.json["next"].as_str().unwrap().contains("decisions.json"));
}

#[test]
fn a_reference_off_its_pin_refuses_a_write_and_a_check_reads_the_checked_in_list() {
    // Given written tables, then a new commit in the reference
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let before = f.text(&f.table("-methods.json"));
    std::fs::write(f.reference().join("apps/mobile/src/Extra.ts"), "export const extra = 1\n").unwrap();
    git(&f.reference(), &["add", "-A"]);
    git(&f.reference(), &["commit", "-qm", "moved on"]);
    let head = git(&f.reference(), &["rev-parse", "HEAD"]);

    // When a write is asked, Then it is refused naming the checkout's commit and the pin's, and nothing is written
    let write = f.run(&[]);
    assert_eq!(write.code, 1, "{}", write.stdout);
    let pin = f.json(f.pin_file())["commit"].as_str().unwrap().to_string();
    let error = write.json["error"].as_str().unwrap();
    assert!(error.contains(&head) && error.contains(&pin), "{error}");
    assert!(write.json["next"].as_str().unwrap().contains("--check"));
    assert_eq!(f.text(&f.table("-methods.json")), before);

    // When a check is asked, Then it passes from the checked-in list
    let check = f.run(&["--check"]);
    assert_eq!(check.code, 0, "{}", check.stdout);
    assert_eq!((check.json["source"].as_str(), check.json["reference"]["atPin"].as_bool()), (Some("methods-list"), Some(false)));
}

#[test]
fn without_the_reference_a_check_rebuilds_from_the_checked_in_list() {
    // Given written tables and no reference checkout
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    std::fs::remove_dir_all(f.reference()).unwrap();

    // When checked, Then the tables are rebuilt from the list and match
    let check = f.run(&["--check"]);
    assert_eq!((check.code, check.json["source"].as_str()), (0, Some("methods-list")), "{}", check.stdout);

    // When the list is missing too, Then the check fails saying how to get the reference
    std::fs::remove_file(f.root().join(f.table("-methods.json"))).unwrap();
    let missing = f.run(&["--check"]);
    assert_eq!(missing.code, 1);
    assert!(missing.json["error"].as_str().unwrap().contains("methods.json is missing"), "{}", missing.stdout);
    assert!(missing.json["next"].as_str().unwrap().contains("submodule:init"));
}

#[test]
fn pending_rises_only_in_a_commit_marked_as_a_pin_bump() {
    // Given tables committed with one row decided not offered
    let f = Fixture::at_pin("t3");
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["decisions"]["rpc:reached.probe"] = json!({"state": "not-offered", "reason": "a fixture decision", "decidedBy": "M5"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    assert_eq!(f.run(&[]).code, 0);
    f.write(".gitignore", "references/\n");
    git(f.root(), &["init", "-q"]);
    git(f.root(), &["add", "-A"]);
    git(f.root(), &["commit", "-qm", "tables"]);
    let pending = f.json(&f.table(".json"))["summary"]["pending"].as_u64().unwrap();

    // When the decision is dropped, the tables rewritten and committed
    decisions["decisions"].as_object_mut().unwrap().remove("rpc:reached.probe");
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    let rewrite = f.run(&[]);
    assert_eq!(rewrite.json["summary"]["pending"].as_u64(), Some(pending + 1));
    // Then, while uncommitted, the rise against HEAD is reported
    assert!(problems(&rewrite).iter().any(|(r, _)| r == "pending-rose"), "{}", rewrite.stdout);
    git(f.root(), &["commit", "-qam", "drop a decision"]);
    // And once committed, the check against HEAD^ fails
    let check = f.run(&["--check"]);
    assert_eq!(check.code, 1, "{}", check.stdout);
    assert!(problems(&check).iter().any(|(r, _)| r == "pending-rose"));
    // And against a base where pending was already this high it passes
    assert_eq!(f.run(&["--check", "--base", "HEAD"]).code, 0);

    // When the commit says it is a pin bump, Then the rise is allowed
    git(f.root(), &["commit", "-q", "--amend", "-m", "Bump the T3 pin\n\nparity: pin-bump"]);
    let bumped = f.run(&["--check"]);
    assert_eq!((bumped.code, problems(&bumped)), (0, vec![]), "{}", bumped.stdout);
}

#[test]
fn an_unknown_app_is_refused_with_the_usage() {
    let dir = tempfile::tempdir().unwrap();
    let run = coverage(dir.path(), &["--app", "slack"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.json["ok"], false);
    assert!(run.json["next"].as_str().unwrap().contains("--app t3|orca"));
}

/// The `trace.json` of a run (`method-trace/1`): one test per `(name, verdict, calls)`, each call `(rows, ok, agent methods answered, executor tools answered)`.
type Calls<'a> = Vec<(Vec<&'a str>, bool, Vec<&'a str>, Vec<&'a str>)>;

fn trace(complete: bool, tests: &[(&str, &str, Calls)]) -> String {
    let hits = |key: &str, names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({key: n, "ok": true})).collect() };
    let tests: Vec<Value> = tests
        .iter()
        .map(|(name, verdict, calls)| json!({"test": name, "verdict": verdict, "ms": 5, "calls": calls.iter().map(|(rows, ok, agent, tools)| json!({"rows": rows, "ok": ok, "agent": hits("method", agent), "executor": hits("tool", tools)})).collect::<Vec<_>>()}))
        .collect();
    serde_json::to_string_pretty(&json!({"schema": "method-trace/1", "app": "t3", "suite": "t3-serve-integration", "sha": "abc", "complete": complete, "tests": tests})).unwrap()
}

/// Decide rows unrecordable: only a row with an oracle or such a reason may be served by a behaviour test's trace.
fn unrecordable(f: &Fixture, ids: &[&str]) {
    let mut decisions = f.json(&f.table("-decisions.json"));
    for id in ids {
        decisions["decisions"][*id] = json!({"unrecordable": "a fixture row no recording shows"});
    }
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
}

/// A written fixture and a test output dir holding `<suite>/trace.json`.
fn with_trace(text: &str) -> (Fixture, tempfile::TempDir) {
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let out = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(out.path().join("t3-serve-integration")).unwrap();
    std::fs::write(out.path().join("t3-serve-integration/trace.json"), text).unwrap();
    (f, out)
}

#[test]
fn a_trace_serves_the_rows_its_passing_tests_called_and_the_evidence_file_is_what_a_later_check_reads() {
    // Given the written tables, and a trace whose passing test called a probe row and a command that forwards to thread.create, and whose failing test called another
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let rows: Vec<String> = f.methods().into_iter().filter(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).collect();
    let (probe, other) = (rows[0].as_str(), rows[1].as_str());
    unrecordable(&f, &[probe, other, "command:reached.create"]);
    let text = trace(
        true,
        &[
            ("chain::passes", "pass", vec![(vec![probe], true, vec![], vec![]), (vec!["command:reached.create"], true, vec!["thread.create", "turn.start"], vec!["write_file"])]),
            ("chain::fails", "fail", vec![(vec![other], true, vec![], vec![])]),
        ],
    );
    let out = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(out.path().join("t3-serve-integration")).unwrap();
    std::fs::write(out.path().join("t3-serve-integration/trace.json"), &text).unwrap();
    let dir = out.path().to_str().unwrap();

    // When the tables are written from the trace's directory
    let run = f.run(&["--traces", dir]);

    // Then the two rows are served, each with its test, and the failing test's row is not
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    assert_eq!(run.json["wrote"], json!([f.table("-evidence.json"), f.table(".json"), f.table(".md")]));
    let table = f.coverage_rows();
    assert_eq!((table[probe]["state"].as_str(), table[probe]["evidence"]["test"].as_str()), (Some("served"), Some("chain::passes")));
    assert_eq!((table["command:reached.create"]["state"].as_str(), table["command:reached.create"]["evidence"]["agent"].clone()), (Some("served"), json!(["thread.create", "turn.start"])));
    assert_eq!(table["command:reached.create"]["evidence"]["executor"], json!(["write_file"]));
    assert_eq!(table[other]["state"], "pending");
    assert_eq!(run.json["summary"]["served"], 2);
    // And the evidence file is the record, naming the runs it was read from, and the markdown names the test
    let evidence = f.json(&f.table("-evidence.json"));
    assert_eq!((evidence["rows"].as_object().unwrap().len(), evidence["source"]["runs"][0]["suite"].as_str(), evidence["source"]["traces"].as_str()), (2, Some("t3-serve-integration"), None));
    assert_eq!(run.json["evidence"]["refreshedFrom"], Value::Null);
    assert!(f.text(&f.table(".md")).contains("evidence: `t3-serve-integration` `chain::passes`"));

    // When the tables are checked without the run, Then the checked-in evidence stands and nothing is open
    let check = f.run(&["--check"]);
    assert_eq!((check.code, problems(&check), check.json["summary"]["served"].clone()), (0, vec![], json!(2)), "{}", check.stdout);
    // And checked against the same run, nothing is stale either
    let again = f.run(&["--check", "--traces", dir]);
    assert_eq!((again.code, problems(&again)), (0, vec![]), "{}", again.stdout);

    // When another test would be the evidence (a name that sorts first), Then the check against that run names the evidence file stale
    std::fs::write(out.path().join("t3-serve-integration/trace.json"), text.replace("chain::passes", "a_chain::passes")).unwrap();
    let moved = f.run(&["--check", "--traces", dir]);
    assert_eq!(moved.code, 1);
    assert!(problems(&moved).iter().any(|(r, rows)| r == "stale" && rows.contains(&f.table("-evidence.json"))), "{}", moved.stdout);
}

#[test]
fn a_refused_call_a_failed_test_an_incomplete_run_and_a_forwarding_row_without_its_target_serve_nothing() {
    // Given a trace in which the probe row's call was refused, a command's call was answered without its target method, a failed test called a row, and the run did not finish
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let rows: Vec<String> = f.methods().into_iter().filter(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).collect();
    let calls: Calls = vec![(vec![rows[0].as_str()], false, vec![], vec![]), (vec!["command:reached.create"], true, vec!["file.list"], vec![]), (vec![rows[1].as_str()], true, vec![], vec![])];
    let incomplete = trace(false, &[("chain::stopped", "pass", calls)]);
    let (f2, out) = (Fixture::at_pin("t3"), tempfile::tempdir().unwrap());
    assert_eq!(f2.run(&[]).code, 0);
    unrecordable(&f2, &[rows[0].as_str(), rows[1].as_str(), "command:reached.create"]);
    std::fs::write(out.path().join("trace.json"), incomplete).unwrap();
    // When the tables are written from the incomplete run
    let run = f2.run(&["--traces", out.path().to_str().unwrap()]);
    // Then no row is served
    assert_eq!((run.code, run.json["summary"]["served"].clone()), (0, json!(0)), "{}", run.stdout);
    // And with the run complete, the refused call and the command without its target still serve nothing, while the unrefused row does
    let calls: Calls = vec![(vec![rows[0].as_str()], false, vec![], vec![]), (vec!["command:reached.create"], true, vec!["file.list"], vec![]), (vec![rows[1].as_str()], true, vec![], vec![])];
    std::fs::write(out.path().join("trace.json"), trace(true, &[("chain::finished", "pass", calls)])).unwrap();
    let done = f2.run(&["--traces", out.path().to_str().unwrap()]);
    let table = f2.coverage_rows();
    assert_eq!(done.code, 0, "{}", done.stdout);
    assert_eq!((table[rows[0].as_str()]["state"].as_str(), table["command:reached.create"]["state"].as_str(), table[rows[1].as_str()]["state"].as_str()), (Some("pending"), Some("pending"), Some("served")));
    drop(f);
}

#[test]
fn a_trace_naming_a_row_the_phone_does_not_reach_fails_the_check_and_a_reverify_note_holds_a_row_a_trace_hit_would_serve() {
    // Given a trace whose passing test called a row nobody has and the probe row, and a reverify note on the probe row
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let probe = f.methods().into_iter().find(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).unwrap();
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["reverify"] = json!({probe.clone(): "the mapper answers it with a canned value"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    let out = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("trace.json"), trace(true, &[("chain::t", "pass", vec![(vec!["rpc:nobody.has.this", probe.as_str()], true, vec![], vec![])])])).unwrap();
    // When written from it
    let run = f.run(&["--traces", out.path().to_str().unwrap()]);
    // Then the unknown row is a problem, and the held row stays pending with its note and no evidence
    assert!(problems(&run).iter().any(|(r, rows)| r == "unknown-trace-row" && rows == &["rpc:nobody.has.this".to_string()]), "{}", run.stdout);
    let table = f.coverage_rows();
    assert_eq!((table[probe.as_str()]["state"].as_str(), table[probe.as_str()]["reverify"].as_str()), (Some("pending"), Some("the mapper answers it with a canned value")));
    assert!(table[probe.as_str()].get("evidence").is_none());
    // And a decision that holds a row the phone does not reach is a stale decision
    decisions["reverify"] = json!({"rpc:nobody.has.this": "x"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    assert!(problems(&f.run(&["--check"])).iter().any(|(r, rows)| r == "stale-decision" && rows == &["rpc:nobody.has.this".to_string()]));
}

#[test]
fn traces_are_read_from_a_trace_file_a_bundle_and_a_dir_and_a_source_with_none_is_refused_with_the_next_step() {
    // Given a written fixture and a trace
    let text = trace(true, &[("chain::t", "pass", vec![(vec!["rpc:reached.probe"], true, vec![], vec![])])]);
    let (f, out) = with_trace(&text);
    unrecordable(&f, &["rpc:reached.probe"]);
    let file = out.path().join("t3-serve-integration/trace.json");
    // When the tables are written from the trace file, Then the row is served
    assert_eq!(f.run(&["--traces", file.to_str().unwrap()]).code, 0);
    assert_eq!(f.coverage_rows()["rpc:reached.probe"]["state"], "served");
    // And from a bundle that lists the trace beside it as a path, as a downloaded bundle does
    std::fs::write(out.path().join("bundle.json"), json!({"schema": 1, "runId": "run-1", "traces": ["t3-serve-integration/trace.json"]}).to_string()).unwrap();
    let bundle = f.run(&["--check", "--traces", out.path().join("bundle.json").to_str().unwrap()]);
    assert_eq!((bundle.code, problems(&bundle)), (0, vec![]), "{}", bundle.stdout);
    // And an empty dir, a missing path and a file that is neither a trace nor a bundle are refused with what to give instead
    let empty = tempfile::tempdir().unwrap();
    std::fs::write(empty.path().join("notes.json"), "{}").unwrap();
    for (source, says) in [(empty.path().to_str().unwrap().to_string(), "no trace.json"), (out.path().join("missing").to_str().unwrap().to_string(), "missing"), (empty.path().join("notes.json").to_str().unwrap().to_string(), "neither a method-trace/1 file nor a bundle")] {
        let refused = f.run(&["--traces", &source]);
        assert_eq!(refused.code, 1, "{source}: {}", refused.stdout);
        assert!(refused.json["error"].as_str().unwrap().contains(says) && refused.json["next"].as_str().is_some(), "{source}: {}", refused.stdout);
    }
}

/// A trace of oracle replays: one test per `(name, cassette provenance, [(diff label, answered)])`, each call naming `row`.
fn replay_trace(row: &str, tests: &[(&str, &str, &[&str])]) -> String {
    let tests: Vec<Value> = tests
        .iter()
        .map(|(name, cassette, diffs)| json!({"test": name, "cassette": cassette, "verdict": "pass", "ms": 1, "calls": diffs.iter().map(|d| json!({"id": d, "rows": [row], "ok": matches!(*d, "clean" | "allowlisted"), "diff": d, "agent": [], "executor": []})).collect::<Vec<_>>()}))
        .collect();
    serde_json::to_string_pretty(&json!({"schema": "method-trace/1", "app": "t3", "suite": "replay", "sha": null, "complete": true, "tests": tests})).unwrap()
}

#[test]
fn a_row_decided_oracle_mimic_is_served_only_by_a_clean_or_allowlisted_diff_of_a_recorded_cassette_and_the_table_names_it() {
    // Given the written tables, and the probe row decided oracle: mimic
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let probe = f.methods().into_iter().find(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).unwrap();
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["decisions"][probe.as_str()] = json!({"oracle": "mimic"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    let out = tempfile::tempdir().unwrap();
    let write = |text: String| std::fs::write(out.path().join("trace.json"), text).unwrap();
    let served = |f: &Fixture| f.coverage_rows()[probe.as_str()].clone();
    // When the replays of the row drifted, or came from a cassette the reference did not record, Then the row stays pending
    write(replay_trace(&probe, &[("set::a", "recorded", &["drift"]), ("set::b", "authored", &["clean"]), ("set::c", "imported", &["clean"])]));
    let run = f.run(&["--traces", out.path().to_str().unwrap()]);
    assert_eq!((run.code, served(&f)["state"].as_str()), (0, Some("pending")), "{}", run.stdout);
    // And a chain call that carries no diff label never serves it either
    write(trace(true, &[("chain::t", "pass", vec![(vec![probe.as_str()], true, vec![], vec![])])]));
    assert_eq!(f.run(&["--traces", out.path().to_str().unwrap()]).code, 0);
    assert_eq!(served(&f)["state"], "pending");
    // When a clean replay of a recorded cassette is the evidence, Then the row is served and its entry and the markdown name the diff and the cassette
    write(replay_trace(&probe, &[("set::z", "recorded", &["clean"])]));
    let run = f.run(&["--traces", out.path().to_str().unwrap()]);
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    let row = served(&f);
    assert_eq!((row["state"].as_str(), row["evidence"]["oracle"].as_str(), row["evidence"]["diff"].as_str(), row["evidence"]["cassette"].as_str()), (Some("served"), Some("mimic"), Some("clean"), Some("recorded")));
    assert!(f.text(&f.table(".md")).contains("(mimic replay: clean diff on a recorded cassette)"));
    // And the checked-in evidence stands for a later check
    assert_eq!(problems(&f.run(&["--check"])), vec![]);
    // And an allowlisted diff serves it too
    write(replay_trace(&probe, &[("set::z", "recorded", &["allowlisted"])]));
    f.run(&["--traces", out.path().to_str().unwrap()]);
    assert_eq!(served(&f)["evidence"]["diff"], "allowlisted");
}

#[test]
fn an_oracle_row_whose_target_names_an_agent_method_is_served_only_when_the_replay_trace_shows_that_method_answered() {
    // Given a probe row decided oracle: mimic whose target names the agent method it forwards to
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let probe = f.methods().into_iter().find(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).unwrap();
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["decisions"][probe.as_str()] = json!({"oracle": "mimic"});
    decisions["targets"][probe.as_str()] = json!("agent:threads.probe");
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    let out = tempfile::tempdir().unwrap();
    let replay = |agent: Value| {
        let call = json!({"id": "i", "rows": [probe], "ok": true, "diff": "clean", "agent": agent, "executor": []});
        let trace = json!({"schema": "method-trace/1", "app": "t3", "suite": "replay", "sha": null, "complete": true, "tests": [{"test": "set::i", "cassette": "recorded", "verdict": "pass", "ms": 1, "calls": [call]}]});
        std::fs::write(out.path().join("trace.json"), trace.to_string()).unwrap();
        f.run(&["--traces", out.path().to_str().unwrap()])
    };
    let row = |f: &Fixture| f.coverage_rows()[probe.as_str()].clone();
    // When the clean replay's call window shows no agent hit, or a hit of another method, Then the row stays pending
    for hits in [json!([]), json!([{"method": "threads.other", "ok": true}])] {
        assert_eq!(replay(hits).code, 0);
        assert_eq!(row(&f)["state"], "pending");
    }
    // When the window shows the method answered, Then the row is served and its evidence names the hit
    assert_eq!(replay(json!([{"method": "threads.probe", "ok": true}])).code, 0);
    let served = row(&f);
    assert_eq!((served["state"].as_str(), served["evidence"]["agent"].clone()), (Some("served"), json!(["threads.probe"])));
    // And a checked-in entry that lost the hit stops serving the row and says why
    let mut evidence = f.json(&f.table("-evidence.json"));
    evidence["rows"][probe.as_str()]["agent"] = json!([]);
    f.write(&f.table("-evidence.json"), &serde_json::to_string_pretty(&evidence).unwrap());
    f.run(&[]);
    let stale = row(&f);
    assert_eq!(stale["state"], "pending");
    assert!(stale["note"].as_str().unwrap().contains("no agent hit for threads.probe"), "{stale}");
}

#[test]
fn an_evidence_file_that_recorded_a_scratch_path_fails_the_check_until_a_refresh_replaces_it() {
    // Given a served probe row whose checked-in evidence says it was read from /tmp
    let text = trace(true, &[("chain::t", "pass", vec![(vec!["rpc:reached.probe"], true, vec![], vec![])])]);
    let (f, out) = with_trace(&text);
    assert_eq!(f.run(&["--traces", out.path().to_str().unwrap()]).code, 0);
    let mut evidence = f.json(&f.table("-evidence.json"));
    evidence["source"]["traces"] = json!("/tmp/orca-traces");
    f.write(&f.table("-evidence.json"), &serde_json::to_string_pretty(&evidence).unwrap());
    // When it is checked, Then the scratch path is a problem
    let check = f.run(&["--check"]);
    assert_eq!(check.code, 1, "{}", check.stdout);
    assert!(problems(&check).iter().any(|(r, _)| r == "scratch-trace-path"), "{}", check.stdout);
    // When the evidence is refreshed from the same run, Then the file is rewritten without it and the check passes
    let refreshed = f.run(&["--traces", out.path().to_str().unwrap()]);
    assert!(refreshed.json["wrote"].as_array().unwrap().contains(&json!(f.table("-evidence.json"))), "{}", refreshed.stdout);
    assert_eq!(f.json(&f.table("-evidence.json"))["source"].get("traces"), None);
    assert_eq!(problems(&f.run(&["--check"])), vec![]);
}

#[test]
fn a_sliced_refresh_replaces_the_evidence_of_the_rows_it_names_and_leaves_every_other_entry_as_it_was() {
    // Given tables whose evidence serves two rows from a first run
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let rows: Vec<String> = f.methods().into_iter().filter(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).collect();
    let (a, b) = (rows[0].as_str(), rows[1].as_str());
    unrecordable(&f, &[a, b]);
    let first = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(first.path().join("t3-serve-integration")).unwrap();
    std::fs::write(first.path().join("t3-serve-integration/trace.json"), trace(true, &[("chain::old", "pass", vec![(vec![a], true, vec![], vec![]), (vec![b], true, vec![], vec![])])])).unwrap();
    assert_eq!(f.run(&["--traces", first.path().to_str().unwrap()]).code, 0);
    let before = f.json(&f.table("-evidence.json"));

    // When a second run, whose tests are named otherwise, refreshes the slice of row a alone
    let second = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(second.path().join("t3-serve-integration")).unwrap();
    std::fs::write(second.path().join("t3-serve-integration/trace.json"), trace(true, &[("chain::new", "pass", vec![(vec![a], true, vec![], vec![]), (vec![b], true, vec![], vec![])])])).unwrap();
    let run = f.run(&["--traces", second.path().to_str().unwrap(), "--rows", a]);

    // Then row a is served by the new test and row b keeps its entry byte for byte
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    let after = f.json(&f.table("-evidence.json"));
    assert_eq!(after["rows"][a]["test"], "chain::new");
    assert_eq!(after["rows"][b], before["rows"][b]);
    assert_eq!(after["rows"].as_object().unwrap().len(), 2);
}

#[test]
fn a_row_served_by_a_behaviour_test_needs_an_unrecordable_reason_and_a_check_names_one_that_has_none() {
    // Given the written tables and a trace whose passing test called the probe row, which has neither an oracle nor an unrecordable reason
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let probe = f.methods().into_iter().find(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).unwrap();
    let out = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("trace.json"), trace(true, &[("behaviour::t", "pass", vec![(vec![probe.as_str()], true, vec![], vec![])])])).unwrap();

    // When the tables are written from it, Then the row is not served
    let run = f.run(&["--traces", out.path().to_str().unwrap()]);
    assert_eq!((run.code, run.json["summary"]["served"].clone()), (0, json!(0)), "{}", run.stdout);

    // And an evidence entry planted for the row is named by the check
    let mut evidence = f.json(&f.table("-evidence.json"));
    evidence["rows"][probe.as_str()] = json!({"suite": "t3-serve-integration", "test": "behaviour::t", "agent": [], "executor": []});
    f.write(&f.table("-evidence.json"), &serde_json::to_string_pretty(&evidence).unwrap());
    let check = f.run(&["--check"]);
    assert_eq!(check.code, 1);
    assert!(problems(&check).iter().any(|(r, rows)| r == "served-without-oracle" && rows == std::slice::from_ref(&probe)), "{}", check.stdout);

    // And with a written reason the row is served and the check has nothing to say about it
    unrecordable(&f, &[probe.as_str()]);
    assert!(problems(&f.run(&["--check"])).iter().all(|(r, _)| r != "served-without-oracle"));
}

/// A bundle dir holding one run of the chain suite (or of `suite` when given) with `tests`.
fn bundle(suite: &str, tests: &[(&str, &str, Calls)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let text = trace(true, tests).replace("\"suite\": \"t3-serve-integration\"", &format!("\"suite\": \"{suite}\""));
    std::fs::write(dir.path().join("trace.json"), text).unwrap();
    dir
}

const CHAIN: &str = "t3-serve-integration";

/// Tables whose evidence serves rows a and b by `chain::old` and row c by `chain::keep`, from a first run.
fn served_by_a_first_run() -> (Fixture, [String; 3]) {
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let rows: Vec<String> = f.methods().into_iter().filter(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).collect();
    let ids = [rows[0].clone(), rows[1].clone(), rows[2].clone()];
    unrecordable(&f, &[&ids[0], &ids[1], &ids[2]]);
    let first = bundle(CHAIN, &[("chain::old", "pass", vec![(vec![&ids[0], &ids[1]], true, vec![], vec![])]), ("chain::keep", "pass", vec![(vec![&ids[2]], true, vec![], vec![])])]);
    assert_eq!(f.run(&["--traces", first.path().to_str().unwrap()]).code, 0);
    assert!(["a", "b", "c"].iter().zip(&ids).all(|(_, id)| f.coverage_rows()[id.as_str()]["state"] == "served"));
    (f, ids)
}

fn state(f: &Fixture, id: &str) -> String {
    f.coverage_rows()[id]["state"].as_str().unwrap().to_string()
}

#[test]
fn a_row_the_refreshing_bundle_never_reached_stays_served_and_the_evidence_file_names_it_as_carried() {
    // Given rows served by a first run, and a bundle of another suite that serves none of them
    let (f, [a, b, _]) = served_by_a_first_run();
    let other = bundle("other-suite", &[("other::t", "pass", vec![])]);

    // When the evidence is refreshed from that bundle
    let run = f.run(&["--traces", other.path().to_str().unwrap()]);

    // Then the rows are still served, and a later check against the same bundle finds nothing stale
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    assert_eq!((state(&f, &a), state(&f, &b)), ("served".to_string(), "served".to_string()));
    assert_eq!(problems(&f.run(&["--check", "--traces", other.path().to_str().unwrap()])), vec![]);
    // And the file tells a carried row from one its traces proved
    let carried = f.json(&f.table("-evidence.json"))["carried"].clone();
    assert!(carried.as_array().unwrap().contains(&json!(a)) && carried.as_array().unwrap().contains(&json!(b)), "{carried}");
}

#[test]
fn a_row_whose_test_failed_in_the_refreshing_run_is_no_longer_served_and_a_check_against_that_run_agrees() {
    // Given rows served by chain::old, and a complete run of the same suite in which chain::old failed
    let (f, [a, b, c]) = served_by_a_first_run();
    let failing = bundle(CHAIN, &[("chain::old", "fail", vec![(vec![&a, &b], true, vec![], vec![])]), ("chain::keep", "pass", vec![(vec![&c], true, vec![], vec![])])]);

    // When the evidence is refreshed from that run
    let run = f.run(&["--traces", failing.path().to_str().unwrap()]);

    // Then the rows chain::old served are pending again, the row of the passing test stays served, and the report names the dropped rows
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    assert_eq!((state(&f, &a), state(&f, &b), state(&f, &c)), ("pending".to_string(), "pending".to_string(), "served".to_string()));
    assert_eq!(run.json["evidence"]["unserved"], json!([a, b]));
    assert_eq!(problems(&f.run(&["--check", "--traces", failing.path().to_str().unwrap()])), vec![]);
}

#[test]
fn a_row_whose_test_was_renamed_or_removed_loses_its_evidence_when_its_suite_ran_in_full() {
    // Given rows served by chain::old, and a complete run of the same suite in which only chain::new exists and serves row a
    let (f, [a, b, _]) = served_by_a_first_run();
    let renamed = bundle(CHAIN, &[("chain::new", "pass", vec![(vec![&a], true, vec![], vec![])])]);

    // When the evidence is refreshed from that run
    let run = f.run(&["--traces", renamed.path().to_str().unwrap()]);

    // Then row a is served by the new name and row b, which nothing serves now, is pending
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    assert_eq!((state(&f, &a), state(&f, &b)), ("served".to_string(), "pending".to_string()));
    assert_eq!(f.coverage_rows()[a.as_str()]["evidence"]["test"], "chain::new");
}

#[test]
fn a_row_held_by_a_reverify_note_or_decided_not_offered_is_not_kept_by_a_refresh() {
    // Given rows served by a first run, a reverify note on row a and a not-offered decision on row b
    let (f, [a, b, c]) = served_by_a_first_run();
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["reverify"] = json!({a.clone(): "the mapper answers it with a canned value"});
    decisions["decisions"][b.as_str()] = json!({"state": "not-offered", "reason": "a fixture row the server does not offer"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    let other = bundle("other-suite", &[("other::t", "pass", vec![])]);

    // When the evidence is refreshed from a bundle that reaches none of them
    f.run(&["--traces", other.path().to_str().unwrap()]);

    // Then neither is served and the untouched row c still is
    assert_eq!((state(&f, &a), state(&f, &b), state(&f, &c)), ("pending".to_string(), "not-offered".to_string(), "served".to_string()));
}

#[test]
fn a_sliced_refresh_keeps_an_unreached_row_inside_the_slice_and_leaves_rows_outside_it_alone() {
    // Given rows a, b and c served by a first run, and a bundle of another suite that reaches none
    let (f, [a, b, c]) = served_by_a_first_run();
    let other = bundle("other-suite", &[("other::t", "pass", vec![])]);

    // When the slice of row a is refreshed from it
    let run = f.run(&["--traces", other.path().to_str().unwrap(), "--rows", &a]);

    // Then every row is still served, and the file names only the row the slice carried
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    assert_eq!((state(&f, &a), state(&f, &b), state(&f, &c)), ("served".to_string(), "served".to_string(), "served".to_string()));
    assert_eq!(f.json(&f.table("-evidence.json"))["carried"], json!([a]));
}

#[test]
fn a_sliced_refresh_from_a_run_where_a_row_s_test_failed_drops_that_row_only() {
    // Given rows served by chain::old, and a run in which chain::old failed
    let (f, [a, b, _]) = served_by_a_first_run();
    let failing = bundle(CHAIN, &[("chain::old", "fail", vec![(vec![&a, &b], true, vec![], vec![])])]);

    // When the slice of row a is refreshed from it
    f.run(&["--traces", failing.path().to_str().unwrap(), "--rows", &a]);

    // Then row a is pending and row b, outside the slice, is still served
    assert_eq!((state(&f, &a), state(&f, &b)), ("pending".to_string(), "served".to_string()));
}

#[test]
fn a_row_hit_only_by_a_replay_trace_stays_served_when_a_chain_only_bundle_refreshes_the_evidence() {
    // Given a probe row decided oracle: mimic and served by a clean replay of a recorded cassette
    let f = Fixture::at_pin("t3");
    assert_eq!(f.run(&[]).code, 0);
    let rows: Vec<String> = f.methods().into_iter().filter(|(id, r)| r["phone"] == true && id.starts_with("rpc:")).map(|(id, _)| id).collect();
    let (probe, other) = (rows[0].as_str(), rows[1].as_str());
    let mut decisions = f.json(&f.table("-decisions.json"));
    decisions["decisions"][probe] = json!({"oracle": "mimic"});
    f.write(&f.table("-decisions.json"), &serde_json::to_string_pretty(&decisions).unwrap());
    unrecordable(&f, &[other]);
    let out = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("trace.json"), replay_trace(probe, &[("set::z", "recorded", &["clean"])])).unwrap();
    assert_eq!(f.run(&["--traces", out.path().to_str().unwrap()]).code, 0);
    assert_eq!(f.coverage_rows()[probe]["state"], "served");

    // When a chain-only bundle, which calls another row, refreshes the evidence
    std::fs::write(out.path().join("trace.json"), trace(true, &[("chain::t", "pass", vec![(vec![other], true, vec![], vec![])])])).unwrap();
    let run = f.run(&["--traces", out.path().to_str().unwrap()]);

    // Then the replay-served row stays served with its mimic evidence, and the chain row is served too
    assert_eq!((run.code, problems(&run)), (0, vec![]), "{}", run.stdout);
    let table = f.coverage_rows();
    assert_eq!((table[probe]["state"].as_str(), table[probe]["evidence"]["oracle"].as_str(), table[probe]["evidence"]["diff"].as_str()), (Some("served"), Some("mimic"), Some("clean")));
    assert_eq!(table[other]["state"], "served");
}

#[test]
fn a_refresh_from_the_bundle_of_one_suite_keeps_the_runs_it_did_not_read_in_the_evidence_source_and_a_reread_suite_replaces_its_own() {
    // Given rows served by a first run of the chain suite, whose run the evidence source lists
    let (f, ids) = served_by_a_first_run();
    let runs = |f: &Fixture| -> Vec<(String, u64)> { f.json(&f.table("-evidence.json"))["source"]["runs"].as_array().unwrap().iter().map(|r| (r["suite"].as_str().unwrap().to_string(), r["tests"].as_u64().unwrap())).collect() };
    assert_eq!(runs(&f), [(CHAIN.to_string(), 2)]);

    // When the evidence is refreshed from the bundle of another suite alone
    let other = bundle("other-suite", &[("other::t", "pass", vec![])]);
    assert_eq!(f.run(&["--traces", other.path().to_str().unwrap()]).code, 0);

    // Then the source lists the chain's earlier run beside the one just read, with the rows it carried still served
    assert_eq!(runs(&f), [(CHAIN.to_string(), 2), ("other-suite".to_string(), 1)]);

    // And a second read of the chain suite that changes its rows replaces its own entry and leaves the other suite's
    let again = bundle(CHAIN, &[("chain::new", "pass", vec![(vec![&ids[0], &ids[1]], true, vec![], vec![])]), ("chain::keep", "pass", vec![(vec![&ids[2]], true, vec![], vec![])]), ("chain::extra", "pass", vec![])]);
    assert_eq!(f.run(&["--traces", again.path().to_str().unwrap()]).code, 0);
    assert_eq!(runs(&f), [("other-suite".to_string(), 1), (CHAIN.to_string(), 3)]);
}
