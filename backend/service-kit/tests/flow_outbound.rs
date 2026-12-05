//! Outbound requests as spans: what a caller's `.traced()` and `.traced_internal()` leave in the trace and on the wire.
#![cfg(feature = "outbound")]

use axum::{http::HeaderMap, routing::get, Router};
use serde_json::Value;
use service_kit::outbound::TracedSend;
use service_kit::telemetry::{build_with, Source, SpanSink};
use std::sync::{Arc, Mutex};
use tracing::Instrument;

struct Recorder(Arc<Mutex<Vec<Value>>>);

impl SpanSink for Recorder {
    fn send(&self, path: &str, body: &Value) -> Result<(), String> {
        if path == "/v1/traces" {
            self.0.lock().unwrap().push(body.clone());
        }
        Ok(())
    }
}

async fn echo(headers: HeaderMap) -> String {
    headers.get("traceparent").and_then(|v| v.to_str().ok()).unwrap_or("none").to_string()
}

async fn serve() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, Router::new().route("/v1/tasks/42", get(echo))).await.unwrap() });
    base
}

#[tokio::test]
async fn given_a_request_in_flight_when_an_internal_call_is_traced_then_the_callee_gets_the_trace_and_a_client_span_is_exported() {
    // Given a subscriber exporting to a recorder and a callee that echoes the traceparent it was sent
    let base = serve().await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let source = Source { service: "svc".into(), version: "1", commit: None, host: None };
    let (dispatch, telemetry) = build_with(source, Vec::new(), Some(Box::new(Recorder(seen.clone()))));
    let client = reqwest::Client::new();

    // When a traced and an untraced-peer call run inside a request span
    let (internal, external) = {
        let _guard = tracing::dispatcher::set_default(&dispatch);
        let parent = tracing::info_span!("request", otel.name = "GET /parent");
        async {
            let internal = client.get(format!("{base}/v1/tasks/42?secret=x")).traced_internal().await.unwrap().text().await.unwrap();
            let external = client.get(format!("{base}/v1/tasks/42")).traced().await.unwrap().text().await.unwrap();
            (internal, external)
        }
        .instrument(parent)
        .await
    };
    telemetry.shutdown();

    // Then only the internal call carried a traceparent, and it names the exported client span
    assert_eq!(external, "none");
    let spans: Vec<Value> = seen.lock().unwrap().iter().flat_map(|b| b["resourceSpans"][0]["scopeSpans"][0]["spans"].as_array().unwrap().clone()).collect();
    let clients: Vec<&Value> = spans.iter().filter(|s| s["kind"] == 3).collect();
    assert_eq!(clients.len(), 2);
    assert!(clients.iter().all(|s| s["name"] == "http.client GET /v1/tasks/{id}"));
    let first = clients.iter().find(|s| internal.contains(s["spanId"].as_str().unwrap())).expect("a client span matches the traceparent");
    assert_eq!(internal, format!("00-{}-{}-01", first["traceId"].as_str().unwrap(), first["spanId"].as_str().unwrap()));
    let parent = spans.iter().find(|s| s["name"] == "GET /parent").unwrap();
    assert_eq!(first["parentSpanId"], parent["spanId"]);
}

#[tokio::test]
async fn given_a_failing_data_operation_when_traced_then_a_named_client_span_is_exported_marked_as_an_error() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let source = Source { service: "svc".into(), version: "1", commit: None, host: None };
    let (dispatch, telemetry) = build_with(source, Vec::new(), Some(Box::new(Recorder(seen.clone()))));

    let result: Result<(), String> = {
        let _guard = tracing::dispatcher::set_default(&dispatch);
        service_kit::trace::traced_db("metrics", "select", async { Err("boom".to_string()) }).await
    };
    telemetry.shutdown();

    assert_eq!(result, Err("boom".into()));
    let span = seen.lock().unwrap()[0]["resourceSpans"][0]["scopeSpans"][0]["spans"][0].clone();
    assert_eq!((span["name"].as_str(), span["kind"].as_u64(), span["status"]["code"].as_u64()), (Some("db.metrics.select"), Some(3), Some(2)));
    let store = span["attributes"].as_array().unwrap().iter().find(|a| a["key"] == "db.store").unwrap();
    assert_eq!(store["value"]["stringValue"], "metrics");
}
