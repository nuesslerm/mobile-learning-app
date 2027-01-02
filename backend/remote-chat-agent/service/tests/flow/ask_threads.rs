//! A one-shot run whose attempt is a thread turn: the ladder picks the model and the CLI, the turn runs through the thread backend, and the
//! run log, the result and the session come out as for any other attempt.
use crate::harness::{post, service, Env, Options};
use async_trait::async_trait;
use axum::http::StatusCode;
use rca_service_core::application::ports::thread_turns::Usage;
use rca_service_core::application::ports::thread_turns::{ThreadFailure, ThreadReply, ThreadTurns};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Scripted {
    asked: Mutex<Vec<(String, Option<String>, String)>>,
    fail_first: bool,
    /// What the turn writes over `add.mjs` in the directory its prompt names.
    writes: Option<&'static str>,
}

#[async_trait]
impl ThreadTurns for Scripted {
    async fn turn(&self, driver: &str, model: Option<&str>, prompt: &str) -> Result<ThreadReply, ThreadFailure> {
        let mut asked = self.asked.lock().unwrap();
        asked.push((driver.into(), model.map(str::to_string), prompt.into()));
        if self.fail_first && asked.len() == 1 {
            return Err(ThreadFailure { timeout: false, message: "the CLI crashed".into() });
        }
        if let Some(content) = self.writes {
            let named = prompt.strip_prefix("Your working directory is ").and_then(|rest| rest.split_once(": ")).expect("the prompt names the directory").0;
            std::fs::write(std::path::Path::new(named).join("add.mjs"), content).unwrap();
        }
        Ok(ThreadReply { text: "the answer".into(), thread: "t-1".into(), usage: Some(Usage { input: Some(10.0), output: Some(2.0), reasoning: None, cache_read: None, cache_write: None }) })
    }
}

fn ready() -> Env {
    let env = Env::new(&[]);
    env.ask_ready();
    env
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_the_thread_backend_when_a_run_names_a_model_then_the_attempt_is_a_turn_on_the_driver_of_that_model_and_its_text_is_the_answer() {
    // Given a service whose one-shot attempts run on the thread backend
    let turns = Arc::new(Scripted::default());
    let svc = service(&ready(), Options { ask_threads: Some(turns.clone()), ..Options::default() });

    // When a run pins a model of the claude family
    let served = svc.send(post("/runs").secret().json(json!({ "prompt": "say hi", "shape": "document", "models": ["anthropic/claude-haiku-4-5"] }))).await;

    // Then the turn ran on the claudeAgent driver with the name that CLI takes, and the answer, session and tokens are the turn's
    assert_eq!(served.status, StatusCode::OK, "{}", served.text());
    let body = served.json();
    assert_eq!((body["ok"].clone(), body["output"]["text"].clone(), body["session"].clone(), body["usage"]["input"].clone()), (json!(true), json!("the answer"), json!("t-1"), json!(10.0)));
    assert_eq!(turns.asked.lock().unwrap().as_slice(), [("claudeAgent".to_string(), Some("claude-haiku-4-5".to_string()), "say hi".to_string())]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_turn_that_fails_when_the_ladder_rotates_then_the_next_model_answers() {
    // Given a thread backend whose first turn fails
    let turns = Arc::new(Scripted { fail_first: true, ..Scripted::default() });
    let svc = service(&ready(), Options { ask_threads: Some(turns.clone()), ..Options::default() });

    // When a run offers two models
    let served = svc.send(post("/runs").secret().json(json!({ "prompt": "say hi", "shape": "document", "models": ["pp/m1", "pp/m2"] }))).await;

    // Then the second model answered and the first attempt is recorded as failed
    let body = served.json();
    assert_eq!((served.status, body["ok"].clone(), body["output"]["text"].clone()), (StatusCode::OK, json!(true), json!("the answer")), "{body}");
    assert_eq!(turns.asked.lock().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_writing_run_with_files_when_the_turn_changes_one_then_it_counts_as_written_and_the_change_comes_back() {
    // Given a turn that rewrites the file it was sent, in the directory its prompt names
    let fixed = "export const add = (a, b) => a + b;\n";
    let turns = Arc::new(Scripted { writes: Some(fixed), ..Scripted::default() });
    let svc = service(&ready(), Options { ask_threads: Some(turns.clone()), ..Options::default() });
    let asked = post("/runs").secret().json(json!({ "prompt": "fix add.mjs", "shape": "implementer:unit", "auto": true, "models": ["pp/m1"], "files": [{ "path": "add.mjs", "content": "export const add = (a, b) => a - b;\n" }] }));

    // When a run that is expected to write is asked for
    let body = svc.send(asked).await.json();

    // Then the attempt is good and the caller gets the changed file
    assert_eq!((body["ok"].clone(), body["output"]["diffStat"].clone()), (json!(true), json!("add.mjs")), "{body}");
    assert_eq!(body["changes"], json!([{ "path": "add.mjs", "content": fixed }]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_writing_run_with_files_when_the_turn_only_talks_then_it_wrote_nothing() {
    let svc = service(&ready(), Options { ask_threads: Some(Arc::new(Scripted::default())), ..Options::default() });
    let body = svc.send(post("/runs").secret().json(json!({ "prompt": "fix add.mjs", "shape": "implementer:unit", "auto": true, "models": ["pp/m1"], "files": [{ "path": "add.mjs", "content": "x" }] }))).await.json();
    assert_eq!((body["ok"].clone(), body["attempts"][0]["verdict"]["failureClass"].clone()), (json!(false), json!("wrote-nothing")), "{body}");
}
