//! Tokens, tickets and the socket's gate, and the routes that take access back (`clients/revoke`, `clients/revoke-others`,
//! `pairing-links/revoke`). Those three need `access:write`; a body the schema refuses is a bare 400 as the pin answers it.
use crate::application::core::{Core, Principal, Refusal, refuse};
use crate::application::ports::{TicketRecord, TokenRecord};
use crate::domain::auth::{hash_secret, opaque_secret, token_id};
use serde_json::{Value, json};
use std::convert::Infallible;
use t3_contracts::{ORCHESTRATION_PROTOCOL_PARAM, wire};
use t3_contracts::scopes::legacy_subset;
use t3_contracts::time::iso;
use t3_contracts::wire::{BEARER_TTL_SECONDS, TICKET_TTL_SECONDS, TOKEN_EXCHANGE_GRANT};
use use_case::blocking::{Handler, Message};

/// This server holds no browser session to open: the credential a browser brings is never one it issued.
pub struct OpenBrowserSession<'a>(pub &'a Value);

impl Message for OpenBrowserSession<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<OpenBrowserSession<'_>> for Core {
    fn handle(&mut self, OpenBrowserSession(body): OpenBrowserSession<'_>) -> Result<Value, Refusal> {
        if !body.get("credential").is_some_and(Value::is_string) {
            return Err(Refusal::bare(400));
        }
        self.log("browser.session.refused", &[]);
        Err(refuse(401, wire::auth_invalid(&opaque_secret(&self.0.ids.random_bytes(16)))))
    }
}

pub struct RevokeClient<'a> {
    pub header: Option<&'a str>,
    pub body: &'a Value,
}

impl Message for RevokeClient<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<RevokeClient<'_>> for Core {
    fn handle(&mut self, RevokeClient { header, body }: RevokeClient<'_>) -> Result<Value, Refusal> {
        self.access_writer(header)?;
        let id = body.get("sessionId").and_then(Value::as_str).ok_or_else(|| Refusal::bare(400))?;
        let revoked = self.0.auth.revoke_token(id).map_err(|e| self.store_failed("client.revoke.failed", e.0))?;
        self.log("client.revoked", &[("revoked", revoked.to_string())]);
        Ok(json!({"revoked": revoked}))
    }
}

pub struct RevokePairingLink<'a> {
    pub header: Option<&'a str>,
    pub body: &'a Value,
}

impl Message for RevokePairingLink<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<RevokePairingLink<'_>> for Core {
    fn handle(&mut self, RevokePairingLink { header, body }: RevokePairingLink<'_>) -> Result<Value, Refusal> {
        self.access_writer(header)?;
        let id = body.get("id").and_then(Value::as_str).ok_or_else(|| Refusal::bare(400))?;
        // The pin matches the whole id: a shorter string is no link's id, though it prefixes some hash
        let revoked = id.chars().count() == crate::domain::auth::ID_LENGTH && self.0.auth.revoke_grant(id).map_err(|e| self.store_failed("pairing.revoke.failed", e.0))?;
        self.log("pairing.link.revoked", &[("revoked", revoked.to_string())]);
        Ok(json!({"revoked": revoked}))
    }
}

/// Every bearer but the caller's own.
pub struct RevokeOtherClients<'a>(pub Option<&'a str>);

impl Message for RevokeOtherClients<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<RevokeOtherClients<'_>> for Core {
    fn handle(&mut self, RevokeOtherClients(header): RevokeOtherClients<'_>) -> Result<Value, Refusal> {
        let principal = self.access_writer(header)?;
        let count = self.0.auth.revoke_other_tokens(&principal.token_id, self.0.clock.now_ms()).map_err(|e| self.store_failed("clients.revoke_others.failed", e.0))?;
        self.log("clients.revoked_others", &[("count", count.to_string())]);
        Ok(json!({"revokedCount": count}))
    }
}

/// `POST /oauth/token`: RFC 8693 token exchange of a pairing code for a 30-day bearer token.
pub struct ExchangePairingCode<'a>(pub &'a [(String, String)]);

impl Message for ExchangePairingCode<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ExchangePairingCode<'_>> for Core {
    fn handle(&mut self, ExchangePairingCode(form): ExchangePairingCode<'_>) -> Result<Value, Refusal> {
        let field = |name: &str| form.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());
        if field("grant_type") != Some(TOKEN_EXCHANGE_GRANT) {
            return Err(refuse(400, wire::bad_request("grant_type is the token-exchange grant")));
        }
        let Some(code) = field("subject_token") else {
            return Err(refuse(400, wire::bad_request("subject_token is the pairing code")));
        };
        let now = self.0.clock.now_ms();
        let grant = match self.0.auth.consume_grant(&hash_secret(code), now) {
            Ok(Ok(grant)) => grant,
            Ok(Err(reason)) => {
                self.log("oauth.exchange.refused", &[("reason", format!("{reason:?}").to_lowercase())]);
                return Err(refuse(401, wire::auth_invalid(&opaque_secret(&self.0.ids.random_bytes(16)))));
            }
            Err(e) => return Err(self.store_failed("oauth.exchange.failed", e.0)),
        };
        let secret = opaque_secret(&self.0.ids.random_bytes(32));
        let hash = hash_secret(&secret);
        let record = TokenRecord { id: token_id(&hash), scopes: grant.scopes.clone(), label: grant.label.clone(), expires_at: now + BEARER_TTL_SECONDS * 1000 };
        self.0.auth.put_token(&hash, &record).map_err(|e| self.store_failed("oauth.exchange.failed", e.0))?;
        self.log("oauth.exchange.ok", &[("tokenId", record.id.clone()), ("label", record.label)]);
        Ok(wire::token_response(&secret, &grant.scopes))
    }
}

pub struct ReadSession<'a>(pub Option<&'a str>);

impl Message for ReadSession<'_> {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<ReadSession<'_>> for Core {
    fn handle(&mut self, ReadSession(header): ReadSession<'_>) -> Result<Value, Infallible> {
        Ok(match self.authenticate(header) {
            Ok(p) => wire::session_state(Some((&p.scopes, &legacy_subset(&p.scopes), &iso(p.expires_at)))),
            Err(_) => wire::session_state(None),
        })
    }
}

/// `POST /api/auth/websocket-ticket[/:use]`: a 5-minute single-use ticket for the socket (`rpc`) or media.
pub struct IssueTicket<'a> {
    pub header: Option<&'a str>,
    pub use_: &'a str,
}

impl Message for IssueTicket<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<IssueTicket<'_>> for Core {
    fn handle(&mut self, IssueTicket { header, use_ }: IssueTicket<'_>) -> Result<Value, Refusal> {
        let principal = self.authenticate(header)?;
        if use_ != "rpc" && use_ != "media" {
            return Err(refuse(400, wire::bad_request("use is rpc or media")));
        }
        let secret = opaque_secret(&self.0.ids.random_bytes(24));
        let expires_at = self.0.clock.now_ms() + TICKET_TTL_SECONDS * 1000;
        let record = TicketRecord { token_id: principal.token_id, scopes: principal.scopes, use_: use_.into() };
        self.0.auth.put_ticket(&hash_secret(&secret), &record, expires_at).map_err(|e| self.store_failed("ws.ticket.failed", e.0))?;
        Ok(wire::ticket_response(&secret, &iso(expires_at)))
    }
}

/// The `/ws` gate: the protocol parameter first (426, before any authentication), then the ticket (401).
pub struct AdmitSocket<'a>(pub &'a [(String, String)]);

impl Message for AdmitSocket<'_> {
    type Output = Principal;
    type Error = Refusal;
}

impl Handler<AdmitSocket<'_>> for Core {
    fn handle(&mut self, AdmitSocket(query): AdmitSocket<'_>) -> Result<Principal, Refusal> {
        let param = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        if param(ORCHESTRATION_PROTOCOL_PARAM) != Some("2") {
            self.log("ws.upgrade.refused", &[("reason", "protocol".into())]);
            return Err(refuse(426, wire::protocol_incompatible()));
        }
        self.socket_ticket(param("wsTicket"), "rpc")
    }
}
