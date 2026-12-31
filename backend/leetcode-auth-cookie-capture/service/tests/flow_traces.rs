//! What the capture listener leaves in the trace. A binary of its own, as `use_case::testing` asks.
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use capture_core::application::capture::CaptureCookieHandler;
use capture_core::application::ports::Ports;
use capture_core::domain::config::{CaptureConfig, Mode};
use capture_core::testing::{Events, FakeBackend, FakeBrowser, FakeClock, FakeDisplays, FakeNotifier};
use capture_service::api;
use secrecy::SecretString;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;
use use_case::testing::Traced;
use use_case::UseCase;

#[tokio::test]
async fn given_a_traced_listener_when_a_capture_is_triggered_then_the_attempt_is_a_span_with_its_outcome() {
    // Given a listener whose attempt ends at once, because the backend has a capture running, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let events = Events::default();
    let ports = Ports {
        backend: Arc::new(FakeBackend::new(&events, false)),
        notifier: Arc::new(FakeNotifier { events: events.clone(), fail: false }),
        browsers: Arc::new(FakeBrowser::new(&events, vec![], vec![])),
        displays: Arc::new(FakeDisplays { events: events.clone() }),
        clock: Arc::new(FakeClock::default()),
    };
    let config = CaptureConfig { mode: Mode::Local, novnc_port: 6081, capture_timeout: Duration::from_secs(10), poll_interval: Duration::from_secs(2), login_url: "https://leetcode.test".into() };
    let app = api::app(UseCase::bind(CaptureCookieHandler::new(config, ports)), SecretString::from("secret"));

    // When a capture is triggered
    let mut trigger = Request::builder().method("POST").uri("/trigger").header("x-capture-trigger-secret", "secret").body(Body::empty()).unwrap();
    trigger.extensions_mut().insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 40000))));
    app.oneshot(trigger).await.unwrap();

    // Then the attempt behind it is in the trace under its own name
    let answered = waits::wait_until_async("the attempt to end", Duration::from_secs(5), async || Some(traced.answered()).filter(|runs| !runs.is_empty())).await.unwrap();
    assert_eq!(answered.into_iter().collect::<Vec<_>>(), [("CaptureCookie".to_string(), vec!["ok".to_string()])]);
}
