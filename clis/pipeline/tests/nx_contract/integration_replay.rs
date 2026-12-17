use crate::nx_cache::{last_line, ran, set, Workspace};
use crate::support::lane_task;
use serde_json::{json, Value};

#[test]
fn integration_scripts_are_planned_in_the_integration_stage_run_through_nx_and_replayed_when_nothing_changed() {
    let w = Workspace::copy();
    // Given a service package whose test:integration only logs its run; the `cargo -p` it names is what links it to a crate
    let (name, root) = w.roots(&["@app/remote-chat-agent"]).remove(0);
    let manifest = w.path(&format!("{root}/package.json"));
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
    m["scripts"]["test:integration"] = json!(format!("echo '{name} test:integration' >> \"$RAN_LOG\" # cargo test --locked -p rca-core"));
    std::fs::write(&manifest, serde_json::to_string_pretty(&m).unwrap()).unwrap();
    // And a copy that is a git repository, so a change is a commit to plan from
    let base = w.commit("The copy");
    let source = format!("{root}/rs/src/main.rs");
    let only = set(&[format!("{name} test:integration").as_str()]);

    w.with_edit(&source, || {
        // When a file of that package changes in a commit
        assert!(crate::support::git_command().args(["add", &source]).current_dir(w.dir.path()).status().unwrap().success());
        let sha = w.commit("Change the service");
        let r = w.wf(&["ci", "plan", "tests", "--changed", "--base", &base, "--sha", &sha, "--json"], &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
        let plan = last_line(&r);
        // Then the plan lists one integration task for the package's script.
        let integration: Vec<Value> = plan["tasks"].as_array().unwrap().iter().filter(|task| task["kind"] == "integration")
            .map(|task| json!({ "package": task["package"], "script": task["script"], "why": task["why"] })).collect();
        assert_eq!(integration, [json!({ "package": name, "script": "test:integration", "why": ["changed"] })], "{plan}");
        // And the integration lane runs it.
        let planned = w.plan("integration", &["run:integration"], vec![lane_task("integration", &format!("{name}:test:integration"), &name)]);
        let (r, did) = w.run_lane_at("integration", &planned, &sha, &[]);
        assert_eq!((r.exit_code, did), (0, only.clone()), "{}\n{}", r.stdout, r.stderr);
        assert_eq!(last_line(&r)["kinds"].as_array().unwrap().iter().map(|k| (k["kind"].clone(), k["target"].clone())).collect::<Vec<_>>(), vec![(json!("integration"), json!("test:integration"))], "{}", r.stdout);

        // When the stage runs again with nothing changed, Then Nx replays it: the log shows no second run
        let (r, did) = w.run_lane_at("integration", &planned, &sha, &[]);
        assert_eq!((r.exit_code, did), (0, ran(&[])), "{}\n{}", r.stdout, r.stderr);
        // When the crate its script names changes, Then it runs again: the plugin links every script's crates
        w.with_edit("libraries/rca-core/src/file_store.rs", || assert_eq!(w.run_lane_at("integration", &planned, &sha, &[]).1, only.clone()));
        // And once the crate is back, it is replayed again
        assert_eq!(w.run_lane_at("integration", &planned, &sha, &[]).1, ran(&[]));
    });
}
