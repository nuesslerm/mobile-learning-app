//! Pair a device with an invitation, a Reader password, or a trusted Tailscale Serve identity.

use super::{respond, Call};
use crate::api::auth::{admin_authorised, unauthorized};
use axum::{extract::ConnectInfo, response::Response};
use std::net::SocketAddr;
use remote_chat_agent_core::domain::ids::iso_from_ms;
use serde_json::json;

/// `POST /agent/v1/pair/invites`: `{code, expiresAt}`.
pub async fn invites(Call { app, req, .. }: Call) -> Response {
    if !admin_authorised(&app, &req) {
        return unauthorized();
    }
    let code = app.orch.engine.ids().hex(6);
    let expires = app.invites.issue(code.clone(), app.opencode.now_ms());
    tracing::info!(event = "pair.invited");
    let mut invitation = json!({ "code": code, "expiresAt": iso_from_ms(expires) });
    if let Some(url) = &app.config.agent_public_url {
        invitation["url"] = json!(url);
    }
    respond(201, &invitation)
}

/// Tailscale Serve replaces the identity header. Only opt in behind that proxy on a trusted local machine.
pub async fn redeem(ConnectInfo(peer): ConnectInfo<SocketAddr>, Call { app, req, body }: Call) -> Response {
    use subtle::ConstantTimeEq;
    let input = body.as_ref().unwrap_or(&serde_json::Value::Null);
    let valid = match (input.get("code"), input.get("password"), input.get("tailscale")) {
        (None, None, Some(serde_json::Value::Bool(true))) => {
            peer.ip().is_loopback()
                && !req.headers.contains_key("origin")
                && req.headers.get_all("tailscale-user-login").iter().count() == 1
                && app.config.reader_tailscale_login.as_deref().is_some_and(|login| req.header("tailscale-user-login") == Some(login))
        }
        (Some(code), None, None) => code.as_str().is_some_and(|code| {
            !code.is_empty() && app.invites.redeem(code, app.opencode.now_ms())
        }),
        (None, Some(password), None) => app.config.reader_password.as_deref()
            .filter(|secret| app.config.api_secret.as_deref() != Some(*secret))
            .zip(password.as_str())
            .is_some_and(|(secret, supplied)| bool::from(secret.as_bytes().ct_eq(supplied.as_bytes()))),
        _ => false,
    };
    if !valid {
        return respond(401, &json!({ "error": "Invalid or expired pairing credential", "code": "UNAUTHORIZED" }));
    }
    let label = body.as_ref().and_then(|b| b["label"].as_str()).map(str::trim).filter(|l| !l.is_empty()).unwrap_or("paired device");
    match app.bearers.mint(label) {
        Ok(minted) => {
            tracing::info!(event = "pair.redeemed", bearer = %minted.bearer.id, label = %minted.bearer.label);
            respond(201, &json!({ "id": minted.bearer.id, "label": minted.bearer.label, "createdAt": minted.bearer.created_at, "token": minted.token }))
        }
        Err(why) => respond(500, &json!({ "error": why, "code": "BEARERS_UNAVAILABLE" })),
    }
}
