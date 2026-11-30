use crate::replay_features::wf_mimic;
use crate::rig::*;
use crate::support::mimic_t3;
use crate::support::*;

#[test]
fn native_reconnect_check_names_rca_differences_and_the_changed_reply() {
    const NATIVE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/plans/orca-mobile-interface/reference/t3/native-open-chat");
    const PROJECT: &str = "100575cc-3acf-45b4-9a47-6fa94d30379e";
    const THREAD: &str = "cbc56f62-cf2b-44e0-82a8-1f7868f70f15";
    const METHOD: &str = "orchestration.subscribeThread";
    const CHANGE: &str = "changed-fixture-reply";

    exec_testkit::case!(SUITE, |case| {
        // Given one fixture project, thread, and message in a disposable RCA stack.
        let chain = Chain::start();
        chain.cli.script("claude", &exec_testkit::Script::of(vec![exec_testkit::Turn::replaying(&[crate::chain::said("The RCA fixture reply")])]).printing_version("0.0.0-flow"));
        let mut phone = Phone::connect(case, &chain);
        let project = json!({"type":"project.create", "commandId":"native-check-project", "projectId":PROJECT,
            "title":"Mimic fixture project", "workspaceRoot": chain.repo.path()});
        assert_eq!(success(&phone.call(case, &chain, &["rpc:projects.mutate"], "projects.mutate", project))["id"], PROJECT);
        let mut thread = thread_create("native-check-thread", THREAD, PROJECT);
        thread["title"] = json!("Mimic fixture chat");
        thread["modelSelection"] = json!({"instanceId":"claudeAgent", "model":"sonnet"});
        success(&phone.command(case, &chain, thread));
        let history = phone.message(case, &chain, THREAD, "native-check-message", "Mimic fixture message");
        assert!(history.to_string().contains("Mimic fixture message"), "{history}");

        // When Mimic checks the native reconnect and a derivative with one changed reply.
        let scratch = tempfile::tempdir().unwrap();
        let output = std::env::var_os("WF_TEST_OUTPUT_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| scratch.path().join("reports"));
        let check = |path: &str, suite: &str| {
            let run = std::process::Command::new(wf_mimic())
                .args(["mimic", "proxy", "check", path, "--addr", &chain.addr.to_string(),
                    "--bind-env", "fx-authorization-1=NATIVE_CHECK_AUTH", "--suite", suite])
                .env("NATIVE_CHECK_AUTH", phone.bearer.strip_prefix("Bearer ").unwrap())
                .env("WF_TEST_OUTPUT_DIR", &output)
                .output().unwrap();
            let result: Value = serde_json::from_slice(&run.stdout).unwrap_or_else(|e| panic!("check returned invalid JSON: {e}"));
            assert_eq!(run.status.code(), Some(1), "{result}");
            assert!(output.join(suite).join("report.json").is_file(), "{result}");
            result
        };
        let original = check(NATIVE, "wf-mimic-proxy-check-rca");

        let mut derived = mimic_t3::load_set(NATIVE);
        let socket = derived.cassette.interactions.iter_mut().find(|row| row.steps.iter().any(|step| step.payload["tag"] == METHOD)).unwrap();
        let socket_id = socket.id.clone();
        let id = socket.steps.iter().find(|step| step.payload["tag"] == METHOD).unwrap().payload["id"].clone();
        let reply = socket.steps.iter_mut().find(|step| step.payload["requestId"] == id && step.payload["values"].is_array()).unwrap();
        reply.payload["values"][0]["nativeCheckChanged"] = json!(CHANGE);
        derived.cassette.seal();
        let changed = scratch.path().join("native-open-chat-changed");
        std::fs::create_dir(&changed).unwrap();
        std::fs::write(changed.join("interactions.jsonl"), derived.cassette.jsonl()).unwrap();
        std::fs::write(changed.join("cassette.json"), serde_json::to_vec(&derived.cassette.header).unwrap()).unwrap();
        std::fs::copy(std::path::Path::new(NATIVE).join("rules.json"), changed.join("rules.json")).unwrap();
        let changed = check(changed.to_str().unwrap(), "wf-mimic-proxy-check-rca-changed");

        // Then the first reported gap names a real route, and the new difference is on the edited socket reply.
        assert_eq!(original["first"]["what"], "GET /.well-known/t3/environment", "{original}");
        assert_eq!(original["first"]["cassette"], "interactions.jsonl:1", "{original}");
        let difference = changed["results"].as_array().unwrap().iter().find(|row| row["id"] == socket_id).unwrap();
        assert!(difference.to_string().contains(CHANGE), "{difference}");
        println!("native reconnect first difference: {}", original["first"]);
    });
}
