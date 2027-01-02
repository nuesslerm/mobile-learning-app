//! A separate listener for Reader and CMLA. No workspace routes, proxy identities or general device tokens.
use super::{health, respond, App, Req};
use crate::api::auth::{agent_socket_bearer, unauthorized};
use axum::{
    extract::{DefaultBodyLimit, State, WebSocketUpgrade},
    response::Response,
    routing::{get, post},
    Extension, Json, Router,
};
use rca_agent_core::{AgentApi, DeviceBearers, Group, Served};
use serde::Deserialize;
use serde_json::json;
use service_kit::rate_limit;
use std::sync::Arc;
use subtle::ConstantTimeEq;

struct ReaderGroup {
    inner: Arc<dyn Group>,
    methods: Vec<Served>,
}

fn allowed(name: &str) -> bool {
    matches!(
        name,
        "problem.destination"
            | "problem.capture"
            | "problem.subscribe"
            | "problem.select"
            | "problem.source"
            | "problem.retry"
    )
}

#[async_trait::async_trait]
impl Group for ReaderGroup {
    fn name(&self) -> agent_api_proto::GroupName {
        self.inner.name()
    }
    fn methods(&self) -> &[Served] {
        &self.methods
    }
    async fn handle(&self, call: rca_agent_core::Call<'_>) -> agent_api_proto::Response {
        self.inner.handle(call).await
    }
}

struct Access {
    devices: Arc<dyn DeviceBearers>,
    api: AgentApi,
    origin: Option<String>,
}

pub fn routers(
    app: Arc<App>,
    devices: Arc<dyn DeviceBearers>,
    origin: Option<String>,
) -> Result<(Router, Router), String> {
    let password = app.config.reader_password.as_deref().unwrap_or_default();
    if password.trim().len() < 20 || Some(password) == app.config.api_secret.as_deref() {
        return Err("Configure a separate Reader password of at least 20 characters".into());
    }
    let inner = app
        .agent_groups
        .groups()
        .iter()
        .find(|group| group.name().as_str() == "agent.problems")
        .ok_or("Reader is unavailable")?
        .clone();
    let methods = inner
        .methods()
        .iter()
        .copied()
        .filter(|item| allowed(item.method.name()))
        .collect();
    let api = AgentApi::new(vec![Arc::new(ReaderGroup { inner, methods })])?;
    let access = Arc::new(Access {
        devices,
        api,
        origin,
    });
    let public = Router::new()
        .route("/health", get(health))
        .route("/agent/v1/pair/origin", get(origin_for_device))
        .route(
            "/agent/v1/pair/redeem",
            post(pair).layer(rate_limit::per_minute(12)),
        )
        .route("/agent/v1/socket", get(socket))
        .layer(rate_limit::per_minute(120))
        .layer(DefaultBodyLimit::max(2048))
        .layer(Extension(access.clone()))
        .with_state(app.clone());
    // Existing devices exchange on the original private origin. Their old credential never leaves it.
    let migration = Router::new()
        .route("/agent/v1/pair/reader", post(migrate))
        .layer(rate_limit::per_minute(12))
        .layer(Extension(access))
        .with_state(app);
    Ok((public, migration))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Password {
    password: String,
    #[serde(rename = "label")]
    _label: Option<String>,
}

fn issue(access: &Access) -> Response {
    match access.devices.mint("Reader") {
        Ok(minted) => respond(
            201,
            &json!({ "token": minted.token, "id": minted.bearer.id, "origin": access.origin }),
        ),
        Err(_) => respond(503, &json!({ "error": "Pairing unavailable" })),
    }
}

async fn pair(
    State(app): State<Arc<App>>,
    Extension(access): Extension<Arc<Access>>,
    Json(input): Json<Password>,
) -> Response {
    if !app
        .config
        .reader_password
        .as_ref()
        .is_some_and(|pw| bool::from(pw.as_bytes().ct_eq(input.password.as_bytes())))
    {
        return unauthorized();
    }
    issue(&access)
}

async fn migrate(
    State(app): State<Arc<App>>,
    Extension(access): Extension<Arc<Access>>,
    req: Req,
) -> Response {
    if agent_socket_bearer(app.bearers.as_ref(), &req).is_none() {
        return unauthorized();
    }
    issue(&access)
}

async fn origin_for_device(Extension(access): Extension<Arc<Access>>, req: Req) -> Response {
    if agent_socket_bearer(access.devices.as_ref(), &req).is_none() {
        return unauthorized();
    }
    respond(200, &json!({ "origin": access.origin }))
}

async fn socket(
    State(app): State<Arc<App>>,
    Extension(access): Extension<Arc<Access>>,
    req: Req,
    upgrade: WebSocketUpgrade,
) -> Response {
    if agent_socket_bearer(access.devices.as_ref(), &req).is_none() {
        return unauthorized();
    }
    upgrade
        .on_upgrade(move |socket| async move { app.serve_socket_with(&access.api, socket).await })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_a_public_reader_when_pairing_then_only_a_password_is_accepted() {
        for input in [
            json!({"code":"abc"}),
            json!({"tailscale":true}),
            json!({"password":"x","tailscale":true}),
        ] {
            assert!(serde_json::from_value::<Password>(input).is_err());
        }
        assert!(
            serde_json::from_value::<Password>(json!({"password":"x","label":"Reader"})).is_ok()
        );
    }
    #[test]
    fn given_a_reader_when_dispatching_then_workspace_and_destructive_methods_are_excluded() {
        for method in [
            "runs.ask",
            "thread.subscribe",
            "problem.delete",
            "problem.archive",
            "problem.unknown",
        ] {
            assert!(!allowed(method));
        }
        assert!(allowed("problem.subscribe") && allowed("problem.capture"));
    }
}
