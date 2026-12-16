//! A one-shot run with no opencode container: the ladder's attempt goes through the executor's bridge, and its staging directory is written at the executor.
use crate::ask_executor_files::executor;
use crate::harness::{post, service_over_transport, Env, Options};
use axum::http::StatusCode;
use rca_cli_driver::testing::opencode_server;
use rca_group_agent::host::FixedLinker;
use rca_service::infrastructure::exec_ports::ExecFiles;
use rca_service::infrastructure::exec_opencode::ExecOpencode;
use serde_json::json;
use std::sync::Arc;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_executor_when_a_run_names_a_model_and_no_directory_then_the_attempt_goes_through_the_bridge_and_the_staging_directory_is_made_at_the_executor() {
    // Given the executor double (files in memory), an opencode behind its bridge, and the service with that bridge and those files as its ports
    let (at, files, _channel, registry) = executor();
    let bridge = Arc::new(ExecOpencode::launched_by(Some("ask-w".into()), Arc::new(FixedLinker(opencode_server()))));
    bridge.bind(registry);
    let env = Env::new(&[("OPENCODE_LADDER_IGNORE_STATS", "1"), ("RCA_ASK_ROOT", "/w/asks")]);
    env.set("OPENCODE_DISPATCH_RUN_LOG", "/w/runs.jsonl");
    env.set("OPENCODE_POOL_LEDGER", &env.home.join("pools.json").to_string_lossy());
    let options = Options { ask_files: Some(Arc::new(ExecFiles::new(at, tokio::runtime::Handle::current()))), ..Options::default() };
    let svc = service_over_transport(&env, options, bridge);

    // When a run pins a model and names no directory
    let served = svc.send(post("/runs").secret().json(json!({ "prompt": "hello", "shape": "document", "models": ["pp/m1"] }))).await;

    // Then the opencode behind the bridge answered, and the run's staging directory and its markers are in the executor's files, none on the service's disk
    assert_eq!(served.status, StatusCode::OK, "{}", served.text());
    assert_eq!(served.json()["ok"], json!(true), "{}", served.text());
    let kept = files.lock().unwrap().keys().cloned().collect::<Vec<_>>();
    assert!(kept.iter().any(|path| path.starts_with("/w/asks/")), "{kept:?}");
    assert!(!std::path::Path::new("/w/asks").exists());
}
