use crate::support::workspace::Workspace;
use crate::support::{last_json, MockReply, MockServer, RunResult};
use serde_json::{json, Value};

fn targets(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|row| row["target"].as_str().unwrap()).collect()
}

fn answered(r: &RunResult, code: i32) -> Value {
    assert_eq!(r.exit_code, code, "{}\n{}", r.stdout, r.stderr);
    last_json(r)
}

#[test]
fn given_a_package_when_it_is_run_then_its_checks_and_tests_run_and_a_kind_narrows_them() {
    // Given a package with a check, a test and a build
    let w = Workspace::new();
    // When it is run by name, then the engine gets its check and its test, and their output is not on stdout
    let r = w.wf(&["run", "app"], &[]);
    let out = answered(&r, 0);
    assert_eq!(w.asked(), ["app:lint app:test parallel=4 fresh=false"]);
    assert_eq!((targets(&out["ran"]), &out["replayed"], &out["failed"]), (vec!["app:lint", "app:test"], &json!([]), &json!([])));
    assert!(r.stderr.contains("what the targets printed") && r.stdout.lines().count() == 1, "{}", r.stdout);
    // When a kind is named, then only it runs
    answered(&w.wf(&["run", "app", "build", "--parallel", "2"], &[]), 0);
    assert_eq!(w.asked(), ["app:build parallel=2 fresh=false"]);
}

#[test]
fn given_the_ids_of_targets_when_they_are_run_then_only_they_are_and_the_list_of_all_targets_is_not_made() {
    // Given a workspace whose targets cannot be listed
    let w = Workspace::new();
    let list = std::fs::read_to_string(w.root().join("tooling/build-engine/graph.ts")).unwrap();
    w.write("tooling/build-engine/graph.ts", "throw new Error('no list')");
    // When two targets of different packages are run by id
    answered(&w.wf(&["run", "app:build", "lib:test"], &[]), 0);
    // Then the engine gets those two
    assert_eq!(w.asked(), ["app:build lib:test parallel=4 fresh=false"]);
    // And a plan of a target nobody has, or a target beside a package, is refused
    w.write("tooling/build-engine/graph.ts", &list);
    assert_eq!(answered(&w.wf(&["run", "app:gone", "--plan"], &[]), 2)["error"], "no target is called app:gone");
    assert_eq!(answered(&w.wf(&["run", "app:build", "lib"], &[]), 2)["error"], "lib is not test, build or check");
}

#[test]
fn given_a_saved_pass_when_its_package_is_run_then_it_is_replayed_unless_fresh() {
    // Given a package whose test passed on this machine
    let w = Workspace::new();
    // When it is run, then the pass is replayed, and with --fresh it runs
    assert_eq!(targets(&answered(&w.wf(&["run", "lib"], &[]), 0)["replayed"]), ["lib:test"]);
    assert_eq!(targets(&answered(&w.wf(&["run", "lib", "--fresh"], &[]), 0)["ran"]), ["lib:test"]);
}

#[test]
fn given_a_failing_target_when_its_package_is_run_then_the_exit_code_and_the_answer_say_which() {
    // Given a test that fails, when its package is run
    let w = Workspace::new();
    let out = answered(&w.wf(&["run", "app"], &[("FAIL", "app:test")]), 1);
    // Then it is named and the check that passed is not
    assert_eq!((out["ok"].clone(), targets(&out["failed"]), targets(&out["ran"])), (json!(false), vec!["app:test"], vec!["app:lint"]));
}

#[test]
fn given_a_changed_file_when_the_change_is_run_then_only_what_reads_it_is() {
    // Given no change, then one uncommitted edit
    let w = Workspace::new();
    assert_eq!(answered(&w.wf(&["run", "--changed"], &[]), 0)["note"], "no target to run");
    w.write("app/a.ts", "2");
    // When the change is run, then the targets that read the file are, and nothing of the other package
    answered(&w.wf(&["run", "--changed"], &[]), 0);
    assert_eq!(w.asked(), ["app:lint app:test parallel=4 fresh=false"]);
}

#[test]
fn given_a_pass_in_the_shared_store_when_a_plan_is_asked_for_then_it_is_left_out_and_nothing_runs() {
    // Given a shared store that holds the check's result
    let w = Workspace::new();
    let store = MockServer::start(None);
    store.routes(&[("HEAD /nx/g0/11", MockReply::text(200, ""))]);
    let url = format!("http://127.0.0.1:{}/", store.port);
    let shared = [("WF_CACHE_DEFAULT", "blob"), ("BUILD_CACHE_READ_PAR_URL", url.as_str())];
    w.write("app/a.ts", "2");
    // When the plan is asked for, then the test is to run, with the file that changed, and the check is saved
    let out = answered(&w.wf(&["run", "--changed", "--plan"], &shared), 0);
    assert_eq!(out["run"], json!([{"target": "app:test", "why": "no saved pass of these inputs", "changed": ["app/a.ts"]}]));
    assert_eq!(out["saved"], json!(["app:lint"]));
    assert!(w.asked().is_empty());
    // When nothing can be saved because this machine has no shared store, then every target is listed with that reason
    let alone = answered(&w.wf(&["run", "app", "--plan"], &[]), 0);
    assert_eq!(targets(&alone["run"]), ["app:lint", "app:test"]);
    assert_eq!(alone["run"][0]["why"], "this machine keeps its task results to itself");
}

#[test]
fn given_a_target_that_does_not_say_what_it_is_when_anything_is_run_then_it_is_refused_by_name() {
    // Given a workspace where one test lost its suite
    let w = Workspace::new();
    let graph = std::fs::read_to_string(w.root().join("graph.json")).unwrap();
    w.write("graph.json", &graph.replacen(r#""suite":"unit""#, r#""suite":null"#, 1));
    // When another package is run
    let out = answered(&w.wf(&["run", "lib"], &[]), 2);
    // Then the test is named and nothing runs
    assert!(out["error"].as_str().unwrap().contains("app:test lacks either `suite`"), "{out}");
    assert!(w.asked().is_empty());
}

#[test]
fn given_a_store_that_cannot_answer_when_a_plan_is_asked_for_then_it_fails_instead_of_running_everything() {
    // Given a shared store that is down
    let w = Workspace::new();
    let store = MockServer::start(None);
    store.queue(vec![MockReply::text(503, "down")], true);
    let url = format!("http://127.0.0.1:{}/", store.port);
    // When a plan is asked for
    let out = answered(&w.wf(&["run", "app", "--plan"], &[("WF_CACHE_DEFAULT", "blob"), ("BUILD_CACHE_READ_PAR_URL", &url)]), 2);
    // Then it is refused
    assert_eq!(out["ok"], false);
}

#[test]
fn given_words_that_name_no_target_when_run_then_the_answer_says_what_to_type() {
    // Given a workspace, when a wrong package, a wrong kind or nothing is asked for
    let w = Workspace::new();
    for (args, said) in [(&["run", "ap"][..], "no package is called ap; close: app"), (&["run", "app", "deploy"], "deploy is not test, build or check"), (&["run", "--plan"], "name one package, or use --changed")] {
        // Then the refusal names it and nothing runs
        assert_eq!(answered(&w.wf(args, &[]), 2)["error"], said);
    }
    assert!(w.asked().is_empty());
}
