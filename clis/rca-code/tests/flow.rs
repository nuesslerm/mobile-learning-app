//! `rca-code ask` against an in-test agent API: a WebSocket server that answers `runs.ask` the way the service does.
use rca_code::{domain, infrastructure};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tungstenite::{accept, Message};

/// Serves one connection: reads one request, hands it to the test, then answers with `reply(request)` or, for `None`, holds the socket open until the client leaves.
fn serve(reply: impl FnOnce(&Value) -> Option<Value> + Send + 'static) -> (String, mpsc::Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (seen, requests) = mpsc::channel();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut socket = accept(stream).unwrap();
        let Message::Text(text) = socket.read().unwrap() else { panic!("a text frame") };
        let request: Value = serde_json::from_str(text.as_str()).unwrap();
        seen.send(request.clone()).unwrap();
        match reply(&request) {
            Some(answer) => socket.send(Message::Text(answer.to_string().into())).unwrap(),
            None => while socket.read().is_ok() {},
        }
    });
    (url, requests)
}

fn ask(prompt: &str, deadline: Duration) -> domain::Ask {
    domain::parse(&["--deadline".to_string(), format!("{}ms", deadline.as_millis()), "--caller".to_string(), "ci".to_string(), prompt.to_string()]).unwrap()
}

#[test]
fn given_a_service_that_answers_when_a_prompt_is_asked_then_the_run_comes_back_and_the_request_carried_the_caller() {
    // Given a service that answers runs.ask with a passed run
    let (url, requests) = serve(|r| Some(json!({"id": r["id"], "result": {"run": {"ok": true, "output": {"text": "four"}}}})));
    // When a prompt is asked
    let run = infrastructure::ask(&url, "bearer", &ask("2+2?", Duration::from_secs(5))).unwrap();
    // Then the run is the service's, its text reads as the answer, and the request named the method, prompt and caller
    assert_eq!(domain::outcome(&run), Ok("four".to_string()));
    let request = requests.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!((request["method"].as_str(), request["params"]["prompt"].as_str(), request["params"]["caller"].as_str()), (Some("runs.ask"), Some("2+2?"), Some("ci")));
}

#[test]
fn given_a_service_that_never_answers_when_asked_then_the_call_ends_at_the_deadline_with_a_reason() {
    // Given a service that reads the request and says nothing
    let (url, _requests) = serve(|_| None);
    let started = Instant::now();
    // When a prompt is asked with a deadline of 400 ms
    let failure = infrastructure::ask(&url, "bearer", &ask("hello", Duration::from_millis(400))).unwrap_err();
    // Then it stops shortly after the deadline, naming the method
    assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
    assert!(failure.contains("runs.ask"), "{failure}");
}

#[test]
fn given_a_service_that_refuses_when_asked_then_its_code_and_message_come_back() {
    // Given a service whose ladder ledger is unavailable
    let (url, _requests) = serve(|r| Some(json!({"id": r["id"], "error": {"code": "LEDGER_UNAVAILABLE", "message": "the pool cooldown ledger is unavailable"}})));
    // When a prompt is asked
    let failure = infrastructure::ask(&url, "bearer", &ask("hello", Duration::from_secs(5))).unwrap_err();
    // Then the refusal is in the reason
    assert!(failure.contains("LEDGER_UNAVAILABLE") && failure.contains("cooldown ledger"), "{failure}");
}

#[test]
fn given_nothing_listening_when_asked_then_it_fails_after_its_attempts_naming_the_url() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    drop(listener);
    let failure = infrastructure::ask(&url, "bearer", &ask("hello", Duration::from_secs(2))).unwrap_err();
    assert!(failure.contains(&url), "{failure}");
}
