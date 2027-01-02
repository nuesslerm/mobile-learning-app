//! A provider's login is the agent API's `accounts` group: the CLI signs itself in and writes its tokens in its own directory, so this side
//! only ever holds a session's id and the prompt the person acts on, never a token.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Follow, Op};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;
use use_case::blocking::{Handler, Message};

/// How long `provider.auth.complete` waits for a login to end before it answers where the login stands.
const COMPLETE_WAIT_MS: u64 = 15_000;

/// What a login stream has told the phone: the provider instance it is for.
pub struct AuthFold {
    instance: String,
}

fn setup_error(instance: &str, operation: &str, e: &AgentError) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": "ProviderSetupError", "instanceId": instance, "operation": operation, "detail": e.message()}))
}

pub(crate) fn refusal(instance: &str, operation: &str, detail: &str) -> QueryFailure {
    setup_error(instance, operation, &AgentError::Failed(detail.into()))
}

fn method_name(id: &str) -> &str {
    match id {
        "device_code" => "Sign in with a device code",
        "paste" => "Sign in by pasting a code",
        other => other,
    }
}

/// `ProviderAuthState` of a login session (the accounts group's `AuthView`), or the idle state of a provider with none.
fn auth_state(instance: &str, view: Option<&Value>, methods: &[Value]) -> Value {
    let mut state = json!({"instanceId": instance, "phase": "idle", "flowId": null, "authorizationUrl": null, "expiresAt": null, "message": null, "interaction": null, "credentialOwner": "provider"});
    if !methods.is_empty() {
        state["methods"] = json!(methods);
    }
    let Some(view) = view.filter(|v| v.is_object()) else { return state };
    let (auth, url, code) = (view["auth"].as_str().unwrap_or_default(), view["url"].as_str(), view["code"].as_str());
    let pending = view["status"] == "pending";
    state["phase"] = json!(match view["status"].as_str() {
        Some("succeeded") => "succeeded",
        Some("failed") => "failed",
        Some("cancelled") => "cancelled",
        _ if url.is_some() || code.is_some() => "waiting",
        _ => "starting",
    });
    state["flowId"] = json!(auth);
    state["authorizationUrl"] = url.map_or(Value::Null, Value::from);
    state["message"] = view["error"].clone();
    if let (true, Some(url)) = (pending, url) {
        state["interaction"] = match (code, view["method"].as_str()) {
            (Some(code), _) => json!({"type": "deviceCode", "id": auth, "url": url, "userCode": code}),
            (None, Some("paste")) => json!({"type": "terminal", "id": auth, "output": format!("Open {url}, sign in and paste the code it shows."), "outputOffset": 0}),
            _ => json!({"type": "browser", "id": auth, "url": url, "requiresConsent": false}),
        };
    }
    state
}

/// The code a pasted address carries (`?code=`), or the text itself when it is not an address.
fn pasted_code(text: &str) -> String {
    let text = text.trim();
    let query = text.split_once('?').map(|(_, q)| q.split('#').next().unwrap_or(q));
    query.and_then(|q| q.split('&').find_map(|pair| pair.strip_prefix("code="))).filter(|c| !c.is_empty()).unwrap_or(text).to_string()
}

/// `provider.auth.start`: the CLI's login begins and the state names the address (and the code) the person opens.
pub struct StartProviderSignIn<'a>(pub &'a Value);

impl Message for StartProviderSignIn<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<StartProviderSignIn<'_>> for Core {
    fn handle(&mut self, StartProviderSignIn(payload): StartProviderSignIn<'_>) -> Result<Value, QueryFailure> {
        let instance = field(payload, "instanceId")?;
        self.configured_instance(instance, "start")?;
        let method = payload.get("methodId").and_then(Value::as_str).filter(|m| !m.is_empty()).map(str::to_string);
        let started = self.account(instance, "start", &Op::AuthStart { provider: instance.into(), method })?;
        let (auth, method) = (started["auth"]["auth"].as_str().unwrap_or_default(), started["auth"]["method"].as_str().unwrap_or_default());
        self.held().keep(instance, auth, method);
        self.log("provider.auth.started", &[("instance", instance.to_string()), ("method", method.to_string())]);
        Ok(self.state_of(instance, &started))
    }
}

/// `provider.auth.respond`: the text a person pasted goes to the CLI that asked for it. A credential never passes through here: the CLI is
/// signed in by its own flow.
pub struct AnswerProviderSignIn<'a>(pub &'a Value);

impl Message for AnswerProviderSignIn<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<AnswerProviderSignIn<'_>> for Core {
    fn handle(&mut self, AnswerProviderSignIn(payload): AnswerProviderSignIn<'_>) -> Result<Value, QueryFailure> {
        let (instance, flow) = (field(payload, "instanceId")?, field(payload, "flowId")?);
        self.configured_instance(instance, "respond")?;
        let response = payload.get("response").filter(|r| r.is_object()).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"response\"]".into()))?;
        let op = match response["type"].as_str() {
            Some("terminal") => Op::AuthRespond { auth: flow.into(), text: response["data"].as_str().unwrap_or_default().trim_end_matches(['\r', '\n']).to_string() },
            Some("browser") if response["action"] == "decline" => Op::AuthCancel { auth: flow.into() },
            Some("browser") => Op::AuthComplete { auth: flow.into(), timeout_ms: 0 },
            Some("credentials") => return Err(refusal(instance, "respond", "A provider is signed in by its own flow: t3 never takes a credential, so open the address the login shows")),
            _ => return Err(QueryFailure::Defect("Expected a response of type browser, terminal or credentials\n  at [\"response\", \"type\"]".into())),
        };
        let answered = self.account(instance, "respond", &op)?;
        Ok(self.state_of(instance, &answered))
    }
}

/// `provider.auth.complete`: a login that is finished by the address the person was sent back to hands the CLI its code, then waits for the
/// login to end. A device-code login has no address to hand over, so it only waits.
pub struct CompleteProviderSignIn<'a>(pub &'a Value);

impl Message for CompleteProviderSignIn<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<CompleteProviderSignIn<'_>> for Core {
    fn handle(&mut self, CompleteProviderSignIn(payload): CompleteProviderSignIn<'_>) -> Result<Value, QueryFailure> {
        let (instance, flow, callback) = (field(payload, "instanceId")?, field(payload, "flowId")?, field(payload, "callbackUrl")?);
        self.configured_instance(instance, "complete")?;
        let paste = self.held().session(instance).is_some_and(|(auth, method)| auth == flow && method == "paste");
        if paste {
            self.account(instance, "complete", &Op::AuthRespond { auth: flow.into(), text: pasted_code(callback) })?;
        }
        let done = self.account(instance, "complete", &Op::AuthComplete { auth: flow.into(), timeout_ms: COMPLETE_WAIT_MS })?;
        Ok(self.state_of(instance, &done))
    }
}

/// `provider.auth.cancel`: the login stops.
pub struct CancelProviderSignIn<'a>(pub &'a Value);

impl Message for CancelProviderSignIn<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<CancelProviderSignIn<'_>> for Core {
    fn handle(&mut self, CancelProviderSignIn(payload): CancelProviderSignIn<'_>) -> Result<Value, QueryFailure> {
        let (instance, flow) = (field(payload, "instanceId")?, field(payload, "flowId")?);
        self.configured_instance(instance, "cancel")?;
        let cancelled = self.account(instance, "cancel", &Op::AuthCancel { auth: flow.into() })?;
        Ok(self.state_of(instance, &cancelled))
    }
}

/// `provider.auth.logout`: the provider's directory is emptied of its login, and the provider is idle again.
pub struct SignOutProvider<'a>(pub &'a Value);

impl Message for SignOutProvider<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<SignOutProvider<'_>> for Core {
    fn handle(&mut self, SignOutProvider(payload): SignOutProvider<'_>) -> Result<Value, QueryFailure> {
        let instance = field(payload, "instanceId")?;
        self.configured_instance(instance, "logout")?;
        self.account(instance, "logout", &Op::AccountsLogout { provider: instance.into() })?;
        self.held().forget(instance);
        self.log("provider.auth.logout", &[("instance", instance.to_string())]);
        Ok(auth_state(instance, None, &self.auth_methods(instance)))
    }
}

/// `provider.auth.subscribe`: the login's state now, and then each state the login passes through, including those of a login started after
/// the stream opened.
pub struct FollowProviderSignIn<'a>(pub &'a Value);

impl Message for FollowProviderSignIn<'_> {
    type Output = (AuthFold, Value);
    type Error = QueryFailure;
}

impl Handler<FollowProviderSignIn<'_>> for Core {
    fn handle(&mut self, FollowProviderSignIn(payload): FollowProviderSignIn<'_>) -> Result<(AuthFold, Value), QueryFailure> {
        let instance = field(payload, "instanceId")?;
        self.configured_instance(instance, "subscribe")?;
        Ok((AuthFold { instance: instance.into() }, self.current_auth_state(instance)))
    }
}

/// `provider.chatgpt.reconnect-profile`: a ChatGPT profile is something T3's own desktop keeps; the Codex CLI behind this server keeps its
/// login in its own directory and offers none to reconnect.
pub struct ReconnectChatGpt<'a>(pub &'a Value);

impl Message for ReconnectChatGpt<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReconnectChatGpt<'_>> for Core {
    fn handle(&mut self, ReconnectChatGpt(payload): ReconnectChatGpt<'_>) -> Result<Value, QueryFailure> {
        self.configured_instance(field(payload, "instanceId")?, "export")?;
        Ok(Value::Null)
    }
}

impl Core {
    /// The accounts group's answer to `op`, or the setup failure the phone shows for `operation` on `instance`.
    pub(crate) fn account(&self, instance: &str, operation: &str, op: &Op) -> Result<Value, QueryFailure> {
        self.agent().run(op).map_err(|e| setup_error(instance, operation, &e))
    }

    /// The methods a provider's CLI signs in by, as `ProviderAuthMethod`s: none when the accounts group does not list the provider.
    fn auth_methods(&self, instance: &str) -> Vec<Value> {
        let listed = self.agent().run(&Op::AccountsList).unwrap_or_default();
        let methods = listed["providers"].as_array().into_iter().flatten().find(|p| p["provider"] == instance).map(|p| p["auth_methods"].clone());
        methods.and_then(|m| m.as_array().cloned()).into_iter().flatten().filter_map(|m| m.as_str().map(str::to_string)).map(|id| json!({"id": id, "name": method_name(&id), "description": null, "type": "agent"})).collect()
    }

    /// The state the login of `instance` stands in: its session as the accounts group has it, else the idle state with the methods on offer.
    fn current_auth_state(&self, instance: &str) -> Value {
        if let Some((auth, _)) = self.held().session(instance) {
            let read = self.agent().run(&Op::AuthComplete { auth, timeout_ms: 0 }).ok().map(|r| r["auth"].clone());
            if let Some(view) = read.filter(|v| v.is_object()) {
                return auth_state(instance, Some(&view), &[]);
            }
        }
        auth_state(instance, None, &self.auth_methods(instance))
    }

    fn state_of(&self, instance: &str, result: &Value) -> Value {
        auth_state(instance, Some(&result["auth"]), &[])
    }

    /// Follows the instance's login on a thread of its own until the app's stream is gone or `stop` is set.
    pub(crate) fn follow_auth(&self, fold: AuthFold, id: Value, to: Sender<(Value, Value)>, stop: Arc<AtomicBool>) {
        let svc = self.clone();
        std::thread::spawn(move || {
            let mut followed: Option<String> = None;
            loop {
                let next = svc.waiter().until("the instance starts a login or the stream ends", Duration::MAX, || {
                    if stop.load(Ordering::SeqCst) {
                        return Some(None);
                    }
                    svc.held().session(&fold.instance).filter(|(auth, _)| followed.as_ref() != Some(auth)).map(Some)
                });
                let Some(Some((auth, _))) = next else { return };
                followed = Some(auth.clone());
                let result = svc.agent().auth_follow(&auth, &mut |view| {
                    if stop.load(Ordering::SeqCst) {
                        return Follow::Stop;
                    }
                    if view.is_null() {
                        return Follow::Continue;
                    }
                    let frame = auth_state(&fold.instance, Some(&view), &[]);
                    if to.send((id.clone(), frame)).is_err() {
                        return Follow::Stop;
                    }
                    Follow::Continue
                });
                if let Err(e) = result {
                    svc.log("provider.auth.stopped", &[("instance", fold.instance.clone()), ("message", e.message())]);
                }
            }
        });
    }

    /// `provider.chatgpt.import-profile` and `provider.chatgpt.handoff.subscribe`: they move a ChatGPT login's tokens through the mapper, which
    /// this server never holds.
    pub(crate) fn chatgpt_refused(&self, payload: &Value, operation: &str) -> QueryFailure {
        let instance = payload.get("instanceId").and_then(Value::as_str).unwrap_or_default();
        refusal(instance, operation, "A ChatGPT login is a credential, and this server never holds one: sign Codex in with provider.auth.start")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_text_a_person_pasted_when_the_code_is_read_then_an_address_gives_its_code_parameter_and_anything_else_is_the_text() {
        // Given an address with the code among other parameters and a fragment, an address without one, and a bare code
        // Then the first gives the code, and the others are what was pasted, trimmed
        assert_eq!(pasted_code("https://x.test/cb?state=s&code=abc123&y=1#frag"), "abc123");
        assert_eq!(pasted_code("  https://x.test/cb?state=s \n"), "https://x.test/cb?state=s");
        assert_eq!(pasted_code("abc123\n"), "abc123");
    }

    #[test]
    fn given_each_status_of_a_login_when_its_state_is_built_then_the_phase_and_interaction_follow_what_the_cli_printed() {
        // Given a login that printed nothing yet, one with an address and a code, a paste one with an address, and the three ends
        let view = |status: &str, url: Option<&str>, code: Option<&str>, method: &str| json!({"auth": "a1", "provider": "codex", "method": method, "status": status, "url": url, "code": code, "error": null});
        let phase = |v: Value| auth_state("codex", Some(&v), &[]);
        // Then the phase is starting until a prompt shows, waiting with it, and the end's own after
        assert_eq!(phase(view("pending", None, None, "device_code"))["phase"], json!("starting"));
        let device = phase(view("pending", Some("https://x.test/d"), Some("AB-1"), "device_code"));
        assert_eq!((device["phase"].clone(), device["interaction"]["type"].clone(), device["interaction"]["userCode"].clone()), (json!("waiting"), json!("deviceCode"), json!("AB-1")));
        assert_eq!(phase(view("pending", Some("https://x.test/p"), None, "paste"))["interaction"]["type"], json!("terminal"));
        assert_eq!(phase(view("pending", Some("https://x.test/p"), None, "browser"))["interaction"]["type"], json!("browser"));
        // And an ended login has no interaction and a failed one carries the CLI's error as the message
        let failed = phase(json!({"auth": "a1", "method": "paste", "status": "failed", "url": "https://x.test/p", "code": null, "error": "bad code"}));
        assert_eq!((failed["phase"].clone(), failed["message"].clone(), failed["interaction"].clone()), (json!("failed"), json!("bad code"), Value::Null));
        assert_eq!((phase(view("succeeded", None, None, "paste"))["phase"].clone(), phase(view("cancelled", None, None, "paste"))["phase"].clone()), (json!("succeeded"), json!("cancelled")));
        // And no session is the idle state with the methods on offer
        assert_eq!(auth_state("codex", None, &[json!({"id": "paste"})])["methods"], json!([{"id": "paste"}]));
    }
}
