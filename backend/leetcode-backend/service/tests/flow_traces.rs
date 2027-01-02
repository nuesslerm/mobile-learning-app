//! What leetcode-backend leaves in the trace. A binary of its own, as `use_case::testing` asks.
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use axum::Router;
use leetcode_backend::api::{self, Settings};
use leetcode_backend_core::application::ports::Ports;
use leetcode_backend_core::testing::{EchoRunner, FakeCapture, FakeLeetcode, FixedClock, MemorySessions};
use secrecy::SecretString;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use tower::ServiceExt;
use use_case::testing::Traced;

async fn ask(app: &Router, method: &str, path: &str, body: Value) {
    let request = Request::builder().method(method).uri(format!("/api/leetcode{path}")).header("authorization", "Bearer seed").header("x-admin-secret", "admin");
    let mut request = request.header("content-type", "application/json").body(Body::from(body.to_string())).unwrap();
    request.extensions_mut().insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 40000))));
    app.clone().oneshot(request).await.unwrap();
}

#[tokio::test]
async fn given_a_traced_service_when_every_route_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a service with no session yet, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let ports = Ports { store: MemorySessions::holding(None), leetcode: FakeLeetcode::signed_in(), capture: FakeCapture::new(), runner: Arc::new(EchoRunner), clock: FixedClock::at(0) };
    let app = api::app(ports, Settings { commit: "abc".into(), bearer: SecretString::from("seed"), admin: SecretString::from("admin"), requests_per_minute: api::REQUESTS_PER_MINUTE });
    let submission = json!({ "slug": "two-sum", "lang": "python3", "questionId": 1, "code": "x", "dataInput": "1" });

    // When a test is asked for before anyone signed in, and then every route in turn
    ask(&app, "POST", "/test", submission.clone()).await;
    ask(&app, "GET", "/login-session", json!(null)).await;
    ask(&app, "POST", "/login-session", json!(null)).await;
    ask(&app, "POST", "/session", json!({ "cookie": "LEETCODE_SESSION=s; csrftoken=c" })).await;
    ask(&app, "GET", "/user-status", json!(null)).await;
    ask(&app, "POST", "/test", submission.clone()).await;
    ask(&app, "POST", "/submit", submission).await;
    ask(&app, "GET", "/poll/i-1", json!(null)).await;
    ask(&app, "POST", "/run", json!({ "lang": "python3", "code": "x", "methodName": "f", "testCases": [] })).await;
    ask(&app, "POST", "/format", json!({ "lang": "python3", "code": "x" })).await;

    // Then each use case is in the trace under its own name, and only the test without a session is an error
    let answered = traced.answered();
    let outcomes: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.join(" "))).collect();
    let ok = |name| (name, "ok".to_string());
    assert_eq!(
        outcomes,
        [ok("CheckSession"), ok("FormatCode"), ok("PollResult"), ok("RunCode"), ok("SaveSession"), ok("ShowLoginCapture"), ok("StartLoginCapture"), ok("SubmitSolution"), ("TestSolution", "error ok".to_string())]
    );
}
