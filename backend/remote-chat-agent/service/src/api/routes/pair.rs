//! `/agent/v1/pair`: a device gets its bearer without an operator typing the secret into it. `invites` (the service secret) answers a code good
//! once for five minutes; `redeem` takes that code, which is the credential, and answers a bearer as `POST /agent/v1/bearers` does.

use super::{respond, Call};
use crate::api::auth::{admin_authorised, unauthorized};
use axum::response::Response;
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

/// `POST /agent/v1/pair/redeem` `{code, label?}`: the bearer and its token (shown once), or 401.
pub async fn redeem(Call { app, body, .. }: Call) -> Response {
    let code = body.as_ref().and_then(|b| b["code"].as_str()).unwrap_or_default();
    if code.is_empty() || !app.invites.redeem(code, app.opencode.now_ms()) {
        return respond(401, &json!({ "error": "Invalid or expired pairing code", "code": "UNAUTHORIZED" }));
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
