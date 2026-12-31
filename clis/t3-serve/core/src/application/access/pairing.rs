//! Pairing codes: minted by `wf t3 pair`, redeemed once at `/oauth/token`. Only the hash of a code is stored.
use crate::application::core::{Core, Refusal};
use crate::application::ports::{AuthStore, Clock, GrantRecord, Ids, Millis, StoreError};
use crate::domain::auth::{hash_secret, pairing_code, token_id, validate_scopes};
use serde_json::{Value, json};
use t3_contracts::wire;
use t3_contracts::scopes::DEFAULT_PAIRING_SCOPES;
use t3_contracts::time::iso;
use t3_contracts::wire::PAIRING_TTL_SECONDS;
use use_case::blocking::{Handler, Message};

pub struct PairingRequest {
    pub scopes: Vec<String>,
    pub label: String,
    pub ttl_seconds: i64,
}

impl Default for PairingRequest {
    fn default() -> Self {
        PairingRequest { scopes: DEFAULT_PAIRING_SCOPES.iter().map(|s| s.to_string()).collect(), label: "wf t3 pair".into(), ttl_seconds: PAIRING_TTL_SECONDS }
    }
}

pub struct Pairing {
    pub code: String,
    pub expires_at: Millis,
    pub scopes: Vec<String>,
    pub label: String,
}

/// A pairing code for the person at the server, who needs no bearer.
pub struct MintCode(pub PairingRequest);

impl Message for MintCode {
    type Output = Pairing;
    type Error = String;
}

pub struct MintCodeHandler<'a> {
    auth: &'a dyn AuthStore,
    clock: &'a dyn Clock,
    ids: &'a dyn Ids,
}

impl<'a> MintCodeHandler<'a> {
    pub fn new(auth: &'a dyn AuthStore, clock: &'a dyn Clock, ids: &'a dyn Ids) -> Self {
        MintCodeHandler { auth, clock, ids }
    }
}

impl Handler<MintCode> for MintCodeHandler<'_> {
    fn handle(&mut self, MintCode(request): MintCode) -> Result<Pairing, String> {
        mint(self.auth, self.clock, self.ids, request)
    }
}

pub(crate) fn mint(auth: &dyn AuthStore, clock: &dyn Clock, ids: &dyn Ids, request: PairingRequest) -> Result<Pairing, String> {
    if request.ttl_seconds <= 0 {
        return Err("the ttl is a positive number of seconds".into());
    }
    let scopes = validate_scopes(&request.scopes)?;
    let code = pairing_code(&ids.random_bytes(32));
    let expires_at = clock.now_ms() + request.ttl_seconds * 1000;
    let grant = GrantRecord { scopes: scopes.clone(), label: request.label.clone() };
    auth.put_grant(&hash_secret(&code), &grant, expires_at).map_err(|StoreError(m)| m)?;
    Ok(Pairing { code, expires_at, scopes, label: request.label })
}

/// `POST /api/auth/pairing-token`: a pairing code for another device, which a client with `access:write` mints and which carries only scopes
/// that client holds itself, so a device can never hand out more than it has.
pub struct MintPairingCode<'a> {
    pub header: Option<&'a str>,
    pub body: &'a Value,
}

impl Message for MintPairingCode<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<MintPairingCode<'_>> for Core {
    fn handle(&mut self, MintPairingCode { header, body }: MintPairingCode<'_>) -> Result<Value, Refusal> {
        let principal = self.access_writer(header)?;
        let label = match body.get("label") {
            None => None,
            Some(v) => Some(v.as_str().map(str::trim).filter(|l| !l.is_empty()).ok_or_else(|| Refusal::bare(400))?.to_string()),
        };
        let scopes: Vec<String> = match body.get("scopes") {
            None => t3_contracts::scopes::DEFAULT_PAIRING_SCOPES.iter().map(|s| s.to_string()).collect(),
            Some(v) => v.as_array().and_then(|a| a.iter().map(|s| s.as_str().map(str::to_string)).collect()).ok_or_else(|| Refusal::bare(400))?,
        };
        if scopes.is_empty() || scopes.iter().enumerate().any(|(i, s)| scopes[..i].contains(s)) || scopes.iter().any(|s| !t3_contracts::scopes::is_scope(s)) {
            return Err(Refusal::bare(400));
        }
        if let Some(missing) = scopes.iter().find(|s| !principal.scopes.contains(s)) {
            return Err(self.insufficient_scope(&principal, missing));
        }
        let request = PairingRequest { scopes, label: label.clone().unwrap_or_else(|| "pairing link".into()), ttl_seconds: wire::PAIRING_TTL_SECONDS };
        let pairing = mint(self.0.auth.as_ref(), self.0.clock.as_ref(), self.0.ids.as_ref(), request).map_err(|e| self.store_failed("pairing.credential.failed", e))?;
        self.log("pairing.credential.minted", &[("tokenId", principal.token_id), ("scopes", pairing.scopes.join(","))]);
        let mut answer = json!({"id": token_id(&hash_secret(&pairing.code)), "credential": pairing.code, "expiresAt": iso(pairing.expires_at)});
        if let Some(label) = label {
            answer["label"] = json!(label);
        }
        Ok(answer)
    }
}
