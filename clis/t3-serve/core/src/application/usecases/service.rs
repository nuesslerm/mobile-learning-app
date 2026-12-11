//! The application facade the driving adapter calls: the descriptor, the token exchange, tickets, the socket gate and the config.
use super::engine::{Dispatched, Engine, Failure};
use super::forward::{is_forwarded, Forwarded};
use super::pairing::{mint, PairingRequest};
use super::projects::FORWARDED as FORWARDED_PROJECTS;
use super::queries::QueryFailure;
use super::runner::Runner;
use crate::domain::command::Command;
use crate::domain::command::Family;
use crate::domain::decider::{may_steer, Effect};
use crate::domain::auth::{hash_secret, opaque_secret, token_id};
use crate::application::ports::{AgentApi, AuthStore, Clock, HostProbe, Ids, Log, MetaStore, ModelCatalog, StorageProbe, TicketRecord, TokenRecord, Waiter};
use super::settings::Held;
use crate::application::rpc::Connection;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use t3_contracts::scopes::legacy_subset;
use t3_contracts::time::iso;
use t3_contracts::wire::{self, ConfigInput, Environment, Model, BEARER_TTL_SECONDS, TICKET_TTL_SECONDS, TOKEN_EXCHANGE_GRANT};
use t3_contracts::ORCHESTRATION_PROTOCOL_PARAM;

#[derive(Debug, Clone)]
pub struct EnvironmentInfo {
    pub id: String,
    pub label: String,
    pub os: String,
    pub arch: String,
    pub server_version: String,
    pub cwd: String,
}

/// An HTTP answer the core decided on instead of a result.
#[derive(Debug)]
pub struct Refusal {
    pub status: u16,
    pub body: Value,
}

#[derive(Debug, Clone)]
pub struct Principal {
    pub token_id: String,
    pub scopes: Vec<String>,
    pub expires_at: i64,
}

pub struct Parts {
    pub env: EnvironmentInfo,
    pub auth: Arc<dyn AuthStore>,
    pub clock: Arc<dyn Clock>,
    /// How the core waits for what it is not told about.
    pub waiter: Arc<dyn Waiter>,
    pub ids: Arc<dyn Ids>,
    pub log: Arc<dyn Log>,
    pub catalog: Arc<dyn ModelCatalog>,
    pub engine: Arc<Engine>,
    pub agent: Arc<dyn AgentApi>,
    /// What links a thread's rows to its log in the agent API: the turn of each run and how far the log is folded.
    pub meta: Arc<dyn MetaStore>,
    /// The machine `server.getHostResources` reads.
    pub host: Arc<dyn HostProbe>,
    /// The database `server.getDatabaseStorage` measures.
    pub storage: Arc<dyn StorageProbe>,
    /// `T3_GUEST_HOST`: the address a guest reaches a link at; none, and no link can be made.
    pub guest_host: Option<String>,
}

#[derive(Clone)]
pub struct Service(pub(crate) Arc<Parts>, pub(super) Arc<Runner>, pub(crate) Arc<Held>, Arc<Mutex<()>>);

pub(super) fn refuse(status: u16, body: Value) -> Refusal {
    Refusal { status, body }
}

impl Refusal {
    /// An answer with no body, which the pin gives a request its schema refuses.
    pub fn bare(status: u16) -> Refusal {
        Refusal { status, body: Value::Null }
    }
}

impl Service {
    pub fn new(parts: Parts) -> Service {
        let runner = Arc::new(Runner::new(parts.agent.clone(), parts.engine.clone(), parts.meta.clone(), parts.log.clone(), parts.waiter.clone()));
        Service(Arc::new(parts), runner, Arc::new(Held::default()), Arc::default())
    }

    pub(crate) fn turn_of_started_run(&self, run: &str) -> Option<String> {
        self.1.turn_of_started_run(run)
    }

    pub fn agent(&self) -> &dyn AgentApi {
        self.1.agent()
    }

    /// Follows the runs a restart left running; called once, when the server starts.
    pub fn resume_runs(&self) {
        self.1.resume();
        // A worktree the server was making when it stopped is made again (or found, when it was recorded): the run still waits for it
        for (thread, run) in self.engine().read(|state| state.entities.iter().flat_map(|(t, e)| e.runs.iter().filter(|r| r["status"] == "preparing" && r["workspacePreparation"].is_object()).map(move |r| (t.clone(), r["id"].as_str().unwrap_or_default().to_string()))).collect::<Vec<_>>()) {
            self.prepare_run(&thread, &run);
        }
    }

    /// Catches a thread's rows up with its log in the agent API before they are read.
    pub fn sync_thread(&self, thread: &str) {
        self.1.sync_thread(thread);
    }

    pub fn start_thread_event_follow(&self, thread: &str, stop: Arc<AtomicBool>) {
        if self.agent().configured() && self.thread_for_agent(thread).is_some() {
            let runner = self.1.clone();
            let thread = thread.to_string();
            std::thread::spawn(move || runner.follow_thread_events(&thread, &stop));
        }
    }

    /// Decides and stores a command, then starts or stops the run it asked for.
    pub fn dispatch(&self, family: Family, raw: &Value) -> Result<Dispatched, Failure> {
        self.dispatch_as(family, raw, true)
    }

    /// `dispatch`, where `announce` says whether a thread it makes is made in the agent API at once. A launch that starts a run as it makes the
    /// thread leaves that to the run.
    pub(super) fn dispatch_as(&self, family: Family, raw: &Value, announce: bool) -> Result<Dispatched, Failure> {
        let parsed = Command::parse(raw, family).ok();
        let fresh = |cmd: &Command| !self.0.engine.accepted(&cmd.command_id).unwrap_or(false);
        let steering = parsed.as_ref().filter(|cmd| family == Family::Thread && may_steer(cmd));
        let _steer_guard = steering.map(|_| self.3.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        let steer = if let Some(cmd) = steering {
            let refused = |message| Failure::Refused { command_id: cmd.command_id.clone(), command_type: cmd.kind.clone(), message };
            if self.0.engine.accepted(&cmd.command_id).map_err(|error| refused(error.0))? {
                None
            } else {
                self.forward_steer(cmd).map_err(refused)?
            }
        } else {
            None
        };
        let forwarded = match &parsed {
            Some(cmd) if family == Family::Thread && is_forwarded(&cmd.kind) && fresh(cmd) && cmd.str("threadId").or(cmd.str("sourceThreadId")).is_none_or(|t| self.0.engine.thread_exists(t)) => {
                let outcome = self.forward(cmd).map_err(|message| Failure::Refused { command_id: cmd.command_id.clone(), command_type: cmd.kind.clone(), message })?;
                Some((cmd.clone(), outcome))
            }
            _ => None,
        };
        if let Some((cmd, Forwarded::Kept)) = &forwarded {
            let sequence = self.0.engine.read(|state| state.last_sequence);
            self.log("command.kept", &[("type", cmd.kind.clone())]);
            return Ok(Dispatched { sequence, row: None, effect: None, replayed: false });
        }
        let project = parsed.as_ref().filter(|cmd| family == Family::Project && FORWARDED_PROJECTS.contains(&cmd.kind.as_str()) && fresh(cmd));
        if let Some(cmd) = project {
            self.project_before(cmd).map_err(|message| Failure::Refused { command_id: cmd.command_id.clone(), command_type: cmd.kind.clone(), message })?;
        }
        let dispatched = self.0.engine.dispatch(family, steer.as_ref().unwrap_or(raw))?;
        if let Some((cmd, _)) = &forwarded {
            self.mirror(cmd);
        }
        if !dispatched.replayed {
            if let Some(cmd) = project {
                self.project_after(cmd);
            }
            if let Some(cmd) = parsed.as_ref().filter(|cmd| announce && family == Family::Thread && cmd.kind == "thread.create") {
                self.thread_created(cmd);
            }
        }
        match &dispatched.effect {
            Some(Effect::Launch(launch)) => self.1.launch(launch.clone()),
            Some(Effect::Queue(launch)) => self.1.queue(launch.clone()),
            Some(Effect::Interrupt { thread_id, hold }) => self.1.interrupt(thread_id, *hold),
            Some(Effect::Follow { thread_id, run_id }) => self.1.resume_queue(thread_id, run_id.clone()),
            Some(Effect::Prepare { thread_id, run_id }) => self.prepare_run(thread_id, run_id),
            None => {}
        }
        Ok(dispatched)
    }

    pub fn env(&self) -> &EnvironmentInfo {
        &self.0.env
    }

    pub fn engine(&self) -> &Engine {
        &self.0.engine
    }

    pub fn now_ms(&self) -> i64 {
        self.0.clock.now_ms()
    }

    pub fn waiter(&self) -> &dyn Waiter {
        &*self.0.waiter
    }

    pub fn log(&self, name: &'static str, fields: &[(&'static str, String)]) {
        self.0.log.event(name, fields);
    }

    fn environment(&self) -> Environment<'_> {
        let e = &self.0.env;
        Environment { id: &e.id, label: &e.label, os: &e.os, arch: &e.arch, server_version: &e.server_version }
    }

    pub fn descriptor(&self) -> Value {
        wire::descriptor(&self.environment())
    }

    pub fn server_config(&self) -> Value {
        let models = self.0.catalog.models();
        let models = models.iter().map(|m| Model { slug: &m.slug, name: &m.name }).collect();
        let mut config = wire::server_config(&ConfigInput { environment: self.descriptor(), cwd: &self.0.env.cwd, models, now: &iso(self.0.clock.now_ms()) });
        if let (Some(settings), Some(map)) = (self.config_settings(), config.as_object_mut()) {
            map.insert("settings".into(), settings);
        }
        let providers = config["providers"].as_array_mut().expect("server_config builds providers");
        for driver in self.apply_provider_catalog(providers) {
            let settings = &mut config["settings"]["providerInstances"];
            if !settings.is_object() {
                *settings = json!({});
            }
            settings.as_object_mut().unwrap().entry(&driver)
                .or_insert_with(|| json!({"driver": driver, "enabled": true}));
        }
        config
    }

    pub(super) fn apply_provider_catalog(&self, rows: &mut [Value]) -> Vec<String> {
        let providers = match self.0.agent.catalog_providers() {
            Ok(providers) => providers,
            Err(error) => {
                self.log("catalog.providers.failed", &[("error", error.message())]);
                return Vec::new();
            }
        };
        let mut installed = Vec::new();
        for provider in providers {
            let Some(row) = rows.iter_mut().find(|row| row["instanceId"] == provider.driver.as_str()) else { continue };
            row["enabled"] = json!(true);
            row["installed"] = json!(true);
            row["status"] = json!("ready");
            // The executor's credential-file probe cannot rule out Keychain or environment login.
            row["auth"]["status"] = json!(if provider.signed_in == Some(true) { "authenticated" } else { "unknown" });
            row.as_object_mut().unwrap().remove("message");
            if provider.driver != "opencode" || provider.models.len() > 1 || row["models"].as_array().is_none_or(Vec::is_empty) {
                row["models"] = json!(provider.models.iter().map(|model| {
                    json!({"slug": model.slug, "name": model.name, "isCustom": false, "capabilities": null})
                }).collect::<Vec<_>>());
            }
            installed.push(provider.driver);
        }
        installed
    }

    /// `mobile.viewPreferences.get`: the phone's workspace view preferences, the server's defaults under what is stored.
    pub fn view_preferences(&self) -> Result<Value, QueryFailure> {
        self.read_view_preferences()
    }

    /// `mobile.viewPreferences.set`: a patch over what is stored; the whole preferences are answered back.
    pub fn set_view_preferences(&self, payload: &Value) -> Result<Value, QueryFailure> {
        self.write_view_preferences(payload)
    }

    /// `POST /oauth/token`: RFC 8693 token exchange of a pairing code for a 30-day bearer token.
    pub fn exchange(&self, form: &[(String, String)]) -> Result<Value, Refusal> {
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

    pub(super) fn store_failed(&self, event: &'static str, error: String) -> Refusal {
        self.log(event, &[("error", error)]);
        refuse(500, json!({"code": "internal", "message": "The server could not reach its store."}))
    }

    /// The principal behind an `Authorization: Bearer` header value.
    pub fn authenticate(&self, header: Option<&str>) -> Result<Principal, Refusal> {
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

    pub fn session(&self, header: Option<&str>) -> Value {
        match self.authenticate(header) {
            Ok(p) => wire::session_state(Some((&p.scopes, &legacy_subset(&p.scopes), &iso(p.expires_at)))),
            Err(_) => wire::session_state(None),
        }
    }

    /// `POST /api/auth/websocket-ticket[/:use]`: a 5-minute single-use ticket for the socket (`rpc`) or media.
    pub fn ticket(&self, header: Option<&str>, use_: &str) -> Result<Value, Refusal> {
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

    /// The principal behind the bearer when it holds `access:write`, which the routes that hand out or take back access need.
    pub(super) fn access_writer(&self, header: Option<&str>) -> Result<Principal, Refusal> {
        let principal = self.authenticate(header)?;
        if !principal.scopes.iter().any(|s| s == "access:write") {
            return Err(self.insufficient_scope(&principal, "access:write"));
        }
        Ok(principal)
    }

    pub(super) fn insufficient_scope(&self, principal: &Principal, scope: &str) -> Refusal {
        self.log("access.scope.refused", &[("scope", scope.to_string()), ("tokenId", principal.token_id.clone())]);
        refuse(403, json!({"_tag": "EnvironmentScopeRequiredError", "code": "insufficient_scope", "requiredScope": scope, "traceId": opaque_secret(&self.0.ids.random_bytes(16))}))
    }

    /// `POST /api/auth/pairing-token`: a pairing code for another device, which a client with `access:write` mints and which carries only scopes
    /// that client holds itself, so a device can never hand out more than it has.
    pub fn pairing_credential(&self, header: Option<&str>, body: &Value) -> Result<Value, Refusal> {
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

    /// The `/ws` gate: the protocol parameter first (426, before any authentication), then the ticket (401).
    pub fn connect(&self, query: &[(String, String)]) -> Result<Connection, Refusal> {
        let param = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        if param(ORCHESTRATION_PROTOCOL_PARAM) != Some("2") {
            self.log("ws.upgrade.refused", &[("reason", "protocol".into())]);
            return Err(refuse(426, wire::protocol_incompatible()));
        }
        let principal = self.socket_ticket(param("wsTicket"), "rpc")?;
        Ok(Connection::new(self.clone(), principal))
    }

    pub(super) fn socket_ticket(&self, ticket: Option<&str>, purpose: &str) -> Result<Principal, Refusal> {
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
