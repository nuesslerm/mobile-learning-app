//! Tells whether a live request is one the recording has. Two tiers: equal once credentials are masked, then equal once the
//! set's rules have masked what varies between runs (ids a client makes up, timestamps).
use super::conductor;
use super::sanitize::without_machine_values;
use mimic_core::json::{canonical, canonical_string};
use mimic_core::rules::{Compiled, Normalizer, Rule, RuleSet, RulesError};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SECRET: &str = "<secret>";

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub strict: String,
    pub loose: String,
    /// The loose form as a value: what a report may show and a diff compares.
    pub shown: Value,
}

/// What a set allows to differ between its recording and a live request, beside what its rules mask.
#[derive(Clone, Debug, Default)]
pub struct Tolerance {
    /// Keys a client sends on some runs and not on others: taken out of both sides before they are compared.
    pub ignore_keys: Vec<String>,
    /// Values of this machine a client may still hold from the run that was recorded, and what stands for each in the recording.
    pub machine: Vec<(String, String)>,
}

pub struct Keys {
    strict: Compiled,
    loose: Compiled,
    tolerance: Tolerance,
}

fn body_value(nz: &mut Normalizer, body: &str, content_type: &str) -> Value {
    if body.is_empty() {
        return Value::Null;
    }
    match serde_json::from_str::<Value>(body) {
        // sorted keys first: the rules number ids in the order they meet them, which must not depend on how a client orders its keys
        Ok(value) => nz.json(&canonical(&value), None),
        Err(_) => nz.body(body, content_type),
    }
}

impl Tolerance {
    fn text(&self, text: &str) -> String {
        if self.machine.is_empty() { text.to_string() } else { without_machine_values(text, &self.machine) }
    }

    fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(text)),
            Value::Array(items) => Value::Array(items.iter().map(|item| self.value(item)).collect()),
            Value::Object(fields) => Value::Object(fields.iter().filter(|(key, _)| !self.ignore_keys.contains(key)).map(|(key, item)| (key.clone(), self.value(item))).collect()),
            other => other.clone(),
        }
    }
}

impl Keys {
    pub fn new(rules: &RuleSet, secret_keys: &[String], tolerance: Tolerance) -> Result<Keys, RulesError> {
        let mut keys: BTreeMap<String, String> = secret_keys.iter().map(|k| (k.clone(), SECRET.to_string())).collect();
        for rule in &rules.rules {
            if let Rule::SecretKey { keys: named } = rule {
                keys.extend(named.keys().map(|k| (k.clone(), SECRET.to_string())));
            }
        }
        let secret = Rule::SecretKey { keys };
        let strict = RuleSet::new(vec![secret.clone()]).compile()?;
        let loose = RuleSet::new(rules.rules.iter().cloned().chain([secret]).collect()).compile()?;
        Ok(Keys { strict, loose, tolerance })
    }

    fn both(&self, form: impl Fn(&mut Normalizer) -> Value) -> Key {
        let strict = form(&mut self.strict.normalizer());
        let loose = form(&mut self.loose.normalizer());
        Key { strict: canonical_string(&strict), loose: canonical_string(&loose), shown: loose }
    }

    pub fn http(&self, method: &str, target: &str, body: &str, content_type: &str) -> Key {
        let (target, body) = (self.tolerance.text(target), self.tolerance.text(body));
        let tolerated = |value: Value| self.tolerance.value(&value);
        self.both(|nz| json!({"method": method.to_uppercase(), "path": nz.path(&target), "body": tolerated(body_value(nz, &body, content_type))}))
    }

    pub fn target(&self, target: &str) -> Key {
        let target = self.tolerance.text(target);
        self.both(|nz| json!(nz.path(&target)))
    }

    pub fn frame(&self, frame: &Value) -> Key {
        let frame = canonical(&self.tolerance.value(frame));
        self.both(|nz| nz.json(&frame, None))
    }
}

/// A recording that could answer: where it is, its two forms and whether it already answered once.
pub struct Candidate<'a> {
    pub at: usize,
    pub key: &'a Key,
    pub used: bool,
}

/// The first unused recording that is equal, strictly before loosely; when every equal one is used, the first of them again.
pub fn pick(candidates: &[Candidate], key: &Key) -> Option<(usize, bool)> {
    for used in [false, true] {
        for strict in [true, false] {
            let equal = |c: &&Candidate| c.used == used && if strict { c.key.strict == key.strict } else { c.key.loose == key.loose };
            if let Some(found) = candidates.iter().find(equal) {
                return Some((found.at, used));
            }
        }
    }
    None
}

/// The envelopes of one socket message: a message holds one value or an array of them.
pub fn envelopes(message: &Value) -> Vec<&Value> {
    match message {
        Value::Array(items) => items.iter().collect(),
        other => vec![other],
    }
}

pub fn id_text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The id a client's envelope asks under: its own `id`, when it does not answer another request.
pub fn request_id(envelope: &Value) -> Option<String> {
    let fields = envelope.as_object()?;
    match envelope["type"].as_str() {
        Some("invoke") => return envelope["id"].as_i64().map(|id| id.to_string()),
        Some("response" | "channel" | "event") => return None,
        _ => {}
    }
    if fields.contains_key("requestId") {
        return None;
    }
    fields.get("id").and_then(id_text)
}

/// The request an envelope belongs to: the `requestId` it names, else its `id`.
pub fn reply_id(envelope: &Value) -> Option<String> {
    match envelope["type"].as_str() {
        Some("response") => return envelope["id"].as_i64().map(|id| id.to_string()),
        Some("invoke" | "channel" | "event") => return None,
        _ => {}
    }
    let fields = envelope.as_object()?;
    fields.get("requestId").or_else(|| fields.get("id")).and_then(id_text)
}

pub fn tag(envelope: &Value) -> &str {
    envelope["_tag"].as_str().or_else(|| conductor::kind(envelope)).unwrap_or_default()
}

/// The operation named by an orchestration, JSON-RPC or Conductor request.
pub fn method(envelope: &Value) -> String {
    if conductor::kind(envelope) == Some("invoke") {
        return envelope["cmd"].as_str().unwrap_or_default().to_string();
    }
    envelope["tag"].as_str().or_else(|| envelope["method"].as_str()).unwrap_or_default().to_string()
}

pub fn without_id(envelope: &Value) -> Value {
    let mut copy = envelope.clone();
    conductor::canonical_channels(&mut copy);
    conductor::omit_diagnostics(&mut copy);
    conductor::normalize_shell_environment_id(&mut copy);
    conductor::normalize_keychain_cache_write(&mut copy);
    conductor::normalize_sidecar_request_id(&mut copy);
    conductor::normalize_sidecar_trace(&mut copy);
    conductor::normalize_shell_exports(&mut copy);
    conductor::normalize_workspace_session_read(&mut copy);
    if let Some(fields) = copy.as_object_mut() {
        fields.remove("id");
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::sanitize::SECRET_KEYS;

    fn keys() -> Keys {
        let secret: Vec<String> = SECRET_KEYS.iter().map(|s| s.to_string()).collect();
        Keys::new(&RuleSet::new(vec![Rule::UuidOrdinal]), &secret, Tolerance::default()).expect("rules compile")
    }

    #[test]
    fn given_a_recorded_turn_when_replayed_under_a_new_trace_then_only_trace_ids_are_ignored() {
        // Given a recorded chat query carrying distributed trace context.
        let key = |method: &str, prompt: &str, trace: &str| {
            let line = json!({"jsonrpc":"2.0","method":method,"params":{"type":"query","id":"fixture-chat",
                "prompt":prompt,"options":{"traceparent":trace}}});
            let request = json!({"type":"invoke","id":1,"cmd":"rpc_to_sidecar","args":{"line":line.to_string()}});
            keys().frame(&without_id(&request)).loose
        };
        let trace = "00-34343434343434343434343434343434-5656565656565656-01";
        for method in ["query", "steer"] {
            let recorded = key(method, "Hold", "00-15151515151515151515151515151515-4242424242424242-01");
            // When the next recording has a fresh trace, the same request still matches.
            assert_eq!(recorded, key(method, "Hold", trace));
            // Then a different prompt, trace flags or malformed context remains distinguishable.
            assert_ne!(recorded, key(method, "Resume", trace));
            assert_ne!(recorded, key(method, "Hold", "00-34343434343434343434343434343434-5656565656565656-00"));
            assert_ne!(recorded, key(method, "Hold", "malformed"));
        }
    }

    #[test]
    fn given_a_workspace_session_query_when_the_workspace_id_repeats_then_the_replay_key_matches() {
        // Given a recorded session read for one workspace.
        let request = |parameters, ids| json!({"type":"invoke", "id":1, "cmd":"plugin:sql|select", "args":{
            "query":format!("SELECT * FROM sessions WHERE (workspace_id IN ({parameters})) AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.local_id = sessions.workspace_id AND (hosting_server_url IS NOT NULL AND hosting_server_url != '' AND hosting_server_url != '/'))"),
            "values":ids
        }});
        let key = |value| keys().frame(&without_id(&value));
        let recorded = key(request("?", json!(["workspace-a"])));

        // When the renderer batches two reads for the same workspace, the query is equivalent.
        assert_eq!(recorded, key(request("?,?", json!(["workspace-a","workspace-a"]))));
        // Then a read covering a different workspace still has a different key.
        assert_ne!(recorded, key(request("?,?", json!(["workspace-a","workspace-b"]))));
        let cache = |parameters, ids| json!({"type":"invoke", "id":1, "cmd":"plugin:sql|select", "args":{
            "db":"sqlite:cache.db", "query":format!("SELECT * FROM sessions WHERE workspace_id IN ({parameters})"),
            "values":ids
        }});
        assert_eq!(key(cache("?", json!(["workspace-a"]))), key(cache("?,?", json!(["workspace-a","workspace-a"]))));

    }

    #[test]
    fn conductor_matches_the_same_git_command_with_fixture_shell_exports() {
        // Given the renderer wraps a Git operation in its recorded and replay environments.
        let request = |prefix: &str, resource: &str| json!({
            "type": "invoke", "id": 1, "cmd": "execute_shell_command",
            "args": {"command": format!("{prefix}{resource}"), "resourceCommand": resource, "shell": "/bin/zsh", "noRcs": true}
        });
        let resource = "cd '/fixture/workspace' && git worktree list";
        let reference = request("export PATH='/home/tools' && export LANG='en_US.UTF-8' && ", resource);
        let replay = request("export PATH='/usr/bin:/bin' && ", resource);

        // When Mimic matches the two requests, Git arguments and other shell prefixes remain meaningful.
        let key = |frame: &Value| keys().frame(&without_id(frame));
        assert_eq!(key(&reference), key(&replay));
        assert_ne!(key(&reference), key(&request("", "cd '/fixture/workspace' && git branch")));
        assert_ne!(key(&reference), key(&request("export GIT_CONFIG='/fixture/gitconfig' && ", resource)));
        assert_ne!(key(&reference), key(&request("echo unexpected && ", resource)));
    }

    #[test]
    fn conductor_local_worktree_probe_matches_without_a_launchd_ssh_socket() {
        // Given the recorded renderer exports a per-login socket before its local Git probe.
        let request = |prefix: &str, resource: &str| json!({
            "type": "invoke", "id": 1, "cmd": "execute_shell_command",
            "args": {"command": format!("{prefix}{resource}"), "resourceCommand": resource, "shell": "/bin/zsh", "noRcs": true}
        });
        let socket = "export SSH_AUTH_SOCK='/var/run/com.apple.launchd.fixture/Listeners' && ";
        let local = "cd \"/fixture/repo\" && git worktree list --porcelain";
        let key = |frame: &Value| keys().frame(&without_id(frame));

        // When the offline renderer runs without the login socket, it matches the same probe.
        assert_eq!(key(&request(socket, local)), key(&request("", local)));

        // Then the socket still matters for a fetch or a command that differs from the probe.
        let fetch = "cd \"/fixture/repo\" && git fetch origin";
        assert_ne!(key(&request(socket, fetch)), key(&request("", fetch)));
        let wrapper = request(socket, local);
        let mut modified = wrapper.clone();
        modified["args"]["command"] = json!(format!("{socket}{local} && git fetch origin"));
        assert_ne!(key(&modified), key(&wrapper));
    }

    #[test]
    fn conductor_keeps_the_wrapped_resource_body_and_matches_the_runtime_shell_id() {
        // Given identical resource commands wrapped in another shell command.
        let request = |id: &str, preamble: &str, wrapped: &str| json!({
            "type":"invoke", "id":1, "cmd":"execute_shell_command_cancellable",
            "args": {"id":id, "command":format!("{preamble}{wrapped}"), "resourceCommand":"test -f fixture.txt", "shell":"zsh"}
        });
        let wrapped = "/bin/zsh -c 'test -f fixture.txt'";
        let reference = request("1796000000000-2", "export PATH='/fixture/tools' && export HOME='/fixture/home' && ", wrapped);
        let replay = request("1796000000300-5", "export PATH='/usr/bin:/bin' && ", wrapped);

        // When the requests are keyed, a changed wrapper and caller-specified ID still differ.
        let key = |frame: &Value| keys().frame(&without_id(frame));
        assert_eq!(key(&reference), key(&replay));
        assert_ne!(key(&reference), key(&request("1796000000300-5", "", "/bin/zsh -c 'test -d fixture.txt'")));
        assert_ne!(key(&reference), key(&request("named-shell", "", wrapped)));
    }

    #[test]
    fn conductor_matches_a_cache_write_to_its_redacted_recording() {
        // Given the recorder replaced the whole private cache with a fixture value.
        let write = |key: &str, value: &str| json!({
            "type": "invoke", "id": 1, "cmd": "set_keychain_setting",
            "args": {"key": key, "value": value}
        });
        let recorded = write("cached_user_data", "fx-conductor-keychain-2");
        let live = write("cached_user_data", r#"{"apiToken":"fx-local","userData":{"id":"fixture"}}"#);

        // When the client writes its cache, key and valid cache shape still matter.
        let key = |frame: &Value| keys().frame(&without_id(frame));
        assert_eq!(key(&recorded), key(&live));
        assert_ne!(key(&recorded), key(&write("cached_user_data", "wrong shape")));
        assert_ne!(key(&recorded), key(&write("conductor_api_token", "fx-conductor-keychain-2")));
    }

    #[test]
    fn conductor_matches_a_roundhouse_credential_cache_write_to_its_redacted_recording() {
        // Given a recorded private cache and a client refreshing its short-lived credentials.
        let write = |key: &str, value: &str| json!({
            "type": "invoke", "id": 1, "cmd": "set_keychain_setting",
            "args": {"key": key, "value": value}
        });
        let name = "roundhouse_credentials";
        let recorded = write(name, "fx-conductor-keychain-4");
        let refreshed = r#"{"http://127.0.0.1:8080":{"apiToken":"fx-local","accessToken":"fx-access","accessTokenExpiresAtMs":4102444800000,"refreshToken":"fx-refresh"}}"#;

        // When comparing cache writes, then the private contents vary but the key and shape still matter.
        let key = |frame: &Value| keys().frame(&without_id(frame));
        assert_eq!(key(&recorded), key(&write(name, refreshed)));
        assert_ne!(key(&recorded), key(&write(name, r#"{"http://127.0.0.1:8080":{"accessToken":"fx-access"}}"#)));
        assert_ne!(key(&recorded), key(&write("conductor_api_token", refreshed)));
    }

    #[test]
    fn conductor_shell_environment_matches_across_runs() {
        // Given the same shell probe runs with a new timestamp and ordinal.
        let request = |id: &str, command: &str| json!({
            "type": "invoke", "id": 1, "cmd": "execute_shell_command_cancellable",
            "args": {"id": id, "command": command, "shell": "/bin/zsh"}
        });
        let first = request("user-shell-env-1796000000000-0", "printenv");
        let second = request("user-shell-env-1796000000010-2", "printenv");

        // When the probes are keyed, only their run-specific arguments are ignored.
        let key = |frame: &Value| keys().frame(&without_id(frame));
        assert_eq!(key(&first), key(&second));
        assert_ne!(key(&first), key(&request("user-shell-env-1796000000010-2", "uname")));
        assert_ne!(key(&first), key(&request("caller-owned-id", "printenv")));
    }

    #[test]
    fn conductor_log_batches_match_without_their_runtime_records() {
        // Given log submissions whose contents and invoke IDs changed.
        let first = json!({"type":"invoke","id":1,"cmd":"submit_app_logs","args":{"records":["first"],"session":"fixture"}});
        let second = json!({"type":"invoke","id":2,"cmd":"submit_app_logs","args":{"records":["second"],"session":"fixture"}});

        // When they are keyed for replay, only the records and invoke ID are dynamic.
        assert_eq!(keys().frame(&without_id(&first)), keys().frame(&without_id(&second)));
        let other = json!({"type":"invoke","id":2,"cmd":"submit_app_logs","args":{"records":["second"],"session":"other"}});
        assert_ne!(keys().frame(&without_id(&first)), keys().frame(&without_id(&other)));
    }

    #[test]
    fn given_a_key_the_set_ignores_and_a_path_of_this_machine_when_keyed_then_the_live_request_equals_the_recording() {
        // Given
        let tolerance = Tolerance { ignore_keys: vec!["httpSnapshotFallback".into()], machine: vec![("/Users/jane".into(), "/fixture/home".into())] };
        let keys = Keys::new(&RuleSet::new(Vec::new()), &[], tolerance).expect("rules compile");

        // When
        let recorded = keys.frame(&json!({"tag": "subscribe", "payload": {"cwd": "/fixture/home/repo"}}));
        let live = keys.frame(&json!({"tag": "subscribe", "payload": {"cwd": "/Users/jane/repo", "httpSnapshotFallback": true}}));
        let other = keys.frame(&json!({"tag": "subscribe", "payload": {"cwd": "/Users/jane/other"}}));

        // Then
        assert_eq!(recorded.strict, live.strict);
        assert_ne!(recorded.strict, other.strict);
    }

    #[test]
    fn given_a_live_credential_and_its_fixture_value_when_keyed_then_the_two_requests_are_strictly_equal() {
        // Given
        let keys = keys();

        // When
        let recorded = keys.http("post", "/ws?wsTicket=fx-ticket-1", r#"{"access_token":"fx-access-token-1","thread":"a"}"#, "application/json");
        let live = keys.http("POST", "/ws?wsTicket=live-ticket-value", r#"{"access_token":"live-token-value","thread":"a"}"#, "application/json");
        let other = keys.http("POST", "/ws?wsTicket=live-ticket-value", r#"{"access_token":"live-token-value","thread":"b"}"#, "application/json");

        // Then
        assert_eq!(recorded.strict, live.strict);
        assert_ne!(recorded.strict, other.strict);
    }

    #[test]
    fn given_an_id_the_client_makes_up_when_keyed_then_only_the_loose_form_is_equal() {
        // Given
        let keys = keys();

        // When
        let recorded = keys.frame(&json!({"tag": "dispatch", "payload": {"commandId": "6f1e6a2e-9d0b-4d7c-8a51-0c2a4b9f1e11"}}));
        let live = keys.frame(&json!({"tag": "dispatch", "payload": {"commandId": "0b7c2f4d-1a3e-4f5a-9b6c-7d8e9f0a1b2c"}}));

        // Then
        assert_ne!(recorded.strict, live.strict);
        assert_eq!(recorded.loose, live.loose);
    }

    #[test]
    fn given_the_same_request_with_its_keys_in_another_order_when_keyed_then_the_ids_it_makes_up_are_numbered_alike() {
        // Given
        let keys = keys();
        let recorded: Value = serde_json::from_str(r#"{"clientId":"mobile-6f1e6a2e-9d0b-4d7c-8a51-0c2a4b9f1e11","environmentId":"0b7c2f4d-1a3e-4f5a-9b6c-7d8e9f0a1b2c","at":1}"#).unwrap();
        let live: Value = serde_json::from_str(r#"{"environmentId":"0b7c2f4d-1a3e-4f5a-9b6c-7d8e9f0a1b2c","at":2,"clientId":"mobile-6f1e6a2e-9d0b-4d7c-8a51-0c2a4b9f1e11"}"#).unwrap();

        // When
        let (recorded, live) = (keys.frame(&recorded), keys.frame(&live));

        // Then
        assert_ne!(recorded.strict, live.strict);
        assert_eq!(recorded.shown["clientId"], live.shown["clientId"]);
        assert_eq!(recorded.shown["environmentId"], live.shown["environmentId"]);
    }

    #[test]
    fn given_two_equal_recordings_when_picked_three_times_then_each_answers_once_and_the_first_answers_again() {
        // Given
        let keys = keys();
        let key = keys.frame(&json!({"tag": "subscribe"}));
        let pick_with = |used: [bool; 2]| pick(&[Candidate { at: 4, key: &key, used: used[0] }, Candidate { at: 9, key: &key, used: used[1] }], &key);

        // When / Then
        assert_eq!(pick_with([false, false]), Some((4, false)));
        assert_eq!(pick_with([true, false]), Some((9, false)));
        assert_eq!(pick_with([true, true]), Some((4, true)));
    }

    #[test]
    fn given_envelopes_of_both_dialects_when_read_then_a_request_and_its_reply_name_the_same_id() {
        // Given
        let ask = json!({"_tag": "Request", "id": "7", "tag": "git.diff"});
        let chunk = json!({"_tag": "Chunk", "requestId": "7"});
        let rpc = json!({"jsonrpc": "2.0", "id": 3, "method": "ping"});

        // When / Then
        assert_eq!((request_id(&ask), reply_id(&chunk), method(&ask)), (Some("7".into()), Some("7".into()), "git.diff".into()));
        assert_eq!((request_id(&chunk), request_id(&rpc), method(&rpc)), (None, Some("3".into()), "ping".into()));
        assert_eq!(without_id(&ask), json!({"_tag": "Request", "tag": "git.diff"}));
    }
}
