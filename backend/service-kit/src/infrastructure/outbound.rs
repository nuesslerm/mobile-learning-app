//! One span per outbound HTTP request, named `http.client METHOD route` and kept as a child of the request that caused it.
//! Every call site ends its `reqwest` builder with `.traced()` instead of `.send()`, so no outbound call goes unmeasured; the
//! `no-untraced-send` rule of `backend/arch-rules` fails a build that goes back to `.send()`.
use reqwest::header::HeaderValue;
use reqwest::{RequestBuilder, Response, Url};
use std::future::Future;
use tracing::{field, Instrument};

/// The URL's path with anything that looks like an identifier or a credential replaced by `{id}`, and no host or query:
/// the span name stays low in cardinality and never carries a secret.
pub fn route_of(url: &Url) -> String {
    let segment = |part: &str| {
        let all_digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let opaque = part.len() >= 16 && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') && part.bytes().any(|b| b.is_ascii_digit());
        if all_digits || opaque { "{id}" } else { part }.to_string()
    };
    let path: Vec<String> = url.path().split('/').filter(|part| !part.is_empty()).map(segment).collect();
    format!("/{}", path.join("/"))
}

pub trait TracedSend {
    /// Sends the request inside an `http.client` span. Nothing is added to the request.
    fn traced(self) -> impl Future<Output = reqwest::Result<Response>> + Send;
    /// As [`traced`](Self::traced), and adds the span's `traceparent` so the callee's spans join this trace. Only for services of this repo.
    fn traced_internal(self) -> impl Future<Output = reqwest::Result<Response>> + Send;
}

async fn send(builder: RequestBuilder, propagate: bool) -> reqwest::Result<Response> {
    let (client, request) = builder.build_split();
    let mut request = request?;
    let method = request.method().to_string();
    let route = route_of(request.url());
    let span = tracing::info_span!(
        "http.client",
        otel.name = %format_args!("http.client {method} {route}"),
        otel.kind = "client",
        http.request.method = %method,
        http.route = %route,
        http.response.status_code = field::Empty,
        otel.status_code = field::Empty,
    );
    if propagate && !request.headers().contains_key("traceparent") {
        if let Some(value) = span.in_scope(telemetry::current_traceparent).and_then(|value| HeaderValue::from_str(&value).ok()) {
            request.headers_mut().insert("traceparent", value);
        }
    }
    let reply = client.execute(request).instrument(span.clone()).await;
    match &reply {
        Ok(response) => {
            span.record("http.response.status_code", response.status().as_u16());
            if response.status().is_server_error() {
                span.record("otel.status_code", "ERROR");
            }
        }
        Err(_) => {
            span.record("otel.status_code", "ERROR");
        }
    }
    reply
}

impl TracedSend for RequestBuilder {
    fn traced(self) -> impl Future<Output = reqwest::Result<Response>> + Send {
        send(self, false)
    }

    fn traced_internal(self) -> impl Future<Output = reqwest::Result<Response>> + Send {
        send(self, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_urls_when_routed_then_ids_and_credentials_become_placeholders_and_host_and_query_are_dropped() {
        let route = |url: &str| route_of(&Url::parse(url).unwrap());
        assert_eq!(route("https://api.example.com/v1/tasks/42?token=secret"), "/v1/tasks/{id}");
        assert_eq!(route("http://127.0.0.1:9/ords/chat/a1b2c3d4e5f6a7b8c9d0/rows"), "/ords/chat/{id}/rows");
        assert_eq!(route("http://h/"), "/");
    }
}
