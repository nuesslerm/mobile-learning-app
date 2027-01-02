//! Who may ask: the bearer, the scope and the protocol a route or a socket needs.
use crate::application::core::{Core, Principal, Refusal, refuse};
use crate::domain::auth::{hash_secret, opaque_secret};
use serde_json::json;
use t3_contracts::wire;
use t3_contracts::environment::EnvironmentError;

const READ_SCOPE: &str = "orchestration:read";

/// What the routes read of the request besides the path.
pub struct EnvironmentRequest<'a> {
    pub authorization: Option<&'a str>,
    pub protocol: Option<&'a str>,
}

impl Core {
    pub(crate) fn environment_refusal(&self, route: &'static str, error: EnvironmentError) -> Refusal {
        let trace_id = opaque_secret(&self.0.ids.random_bytes(16));
        self.log("orchestration.http.refused", &[("route", route.to_string()), ("status", error.status().to_string()), ("traceId", trace_id.clone())]);
        Refusal { status: error.status(), body: error.body(&trace_id) }
    }

    pub(crate) fn environment_gate(&self, route: &'static str, request: &EnvironmentRequest) -> Result<(), Refusal> {
        match request.protocol {
            Some("2") => {}
            None => {
                self.log("orchestration.http.refused", &[("route", route.to_string()), ("status", "400".into())]);
                return Err(Refusal::bare(400));
            }
            Some(_) => {
                self.log("orchestration.http.refused", &[("route", route.to_string()), ("status", "426".into())]);
                return Err(Refusal { status: 426, body: wire::protocol_incompatible() });
            }
        }
        self.read_gate(route, request.authorization)
    }

    /// The bearer (401) and `orchestration:read` (403) of a read route, which the protocol header does not gate.
    pub(crate) fn read_gate(&self, route: &'static str, authorization: Option<&str>) -> Result<(), Refusal> {
        self.scope_gate(route, authorization, READ_SCOPE)
    }

    /// The bearer (401) and the one `scope` (403) a route asks of it.
    pub(crate) fn scope_gate(&self, route: &'static str, authorization: Option<&str>, scope: &'static str) -> Result<(), Refusal> {
        if !authorization.is_some_and(|h| h.starts_with("Bearer ")) {
            return Err(self.environment_refusal(route, EnvironmentError::CredentialMissing));
        }
        let principal = match self.authenticate(authorization) {
            Ok(principal) => principal,
            Err(refused) if refused.status == 401 => return Err(self.environment_refusal(route, EnvironmentError::CredentialInvalid)),
            Err(refused) => return Err(refused),
        };
        if !principal.scopes.iter().any(|s| s == scope) {
            return Err(self.environment_refusal(route, EnvironmentError::ScopeRequired(scope)));
        }
        Ok(())
    }

    /// The principal behind an `Authorization: Bearer` header value.
    pub(crate) fn authenticate(&self, header: Option<&str>) -> Result<Principal, Refusal> {
        let denied = |reason: &'static str| {
            self.log("auth.bearer.refused", &[("reason", reason.to_string())]);
            refuse(401, wire::unauthorized("A valid bearer token is required."))
        };
        let token = header.and_then(|h| h.strip_prefix("Bearer ")).map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| denied("missing"))?;
        let record = self.0.auth.find_token(&hash_secret(token)).map_err(|e| self.store_failed("auth.bearer.failed", e.0))?.ok_or_else(|| denied("unknown"))?;
        if self.0.clock.now_ms() >= record.expires_at {
            return Err(denied("expired"));
        }
        Ok(Principal { token_id: record.id, scopes: record.scopes, expires_at: record.expires_at })
    }

    /// The principal behind the bearer when it holds `access:write`, which the routes that hand out or take back access need.
    pub(crate) fn access_writer(&self, header: Option<&str>) -> Result<Principal, Refusal> {
        let principal = self.authenticate(header)?;
        if !principal.scopes.iter().any(|s| s == "access:write") {
            return Err(self.insufficient_scope(&principal, "access:write"));
        }
        Ok(principal)
    }

    pub(crate) fn insufficient_scope(&self, principal: &Principal, scope: &str) -> Refusal {
        self.log("access.scope.refused", &[("scope", scope.to_string()), ("tokenId", principal.token_id.clone())]);
        refuse(403, json!({"_tag": "EnvironmentScopeRequiredError", "code": "insufficient_scope", "requiredScope": scope, "traceId": opaque_secret(&self.0.ids.random_bytes(16))}))
    }

    pub(crate) fn socket_ticket(&self, ticket: Option<&str>, purpose: &str) -> Result<Principal, Refusal> {
        let denied = |reason: &'static str| {
            self.log("ws.upgrade.refused", &[("reason", reason.to_string())]);
            refuse(401, wire::unauthorized("A valid websocket ticket is required."))
        };
        let ticket = ticket.filter(|t| !t.is_empty()).ok_or_else(|| denied("no_ticket"))?;
        let record = self.0.auth.consume_ticket(&hash_secret(ticket), self.0.clock.now_ms()).map_err(|e| self.store_failed("ws.upgrade.failed", e.0))?.ok_or_else(|| denied("bad_ticket"))?;
        if record.use_ != purpose {
            return Err(denied("wrong_use"));
        }
        self.log("ws.opened", &[("tokenId", record.token_id.clone())]);
        Ok(Principal { token_id: record.token_id, scopes: record.scopes, expires_at: 0 })
    }
}
