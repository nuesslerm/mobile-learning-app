use mimic_core::json::canonical_string;
use serde_json::{json, Value};
use std::collections::HashMap;

const CHANNEL_ARG: &str = "__CHANNEL__:";
const SHELL_ENV_DELIMITER: &str = "_CONDUCTOR_SHELL_ENV_DELIMITER_";

pub fn kind(value: &Value) -> Option<&str> {
    match value["type"].as_str()? {
        kind @ ("invoke" | "response" | "channel") if value["id"].as_i64().is_some() => Some(kind),
        "event" if value["event"].is_string() => Some("event"),
        _ => None,
    }
}

pub fn canonical_observed_json(value: &mut Value) {
    match kind(value) {
        Some("event") if value["event"] == "rpc_from_sidecar" => {
            if let Some(line) = value.pointer_mut("/payload/line") {
                canonical_json_string(line, |message| message["jsonrpc"] == "2.0"
                    && message["method"] == "sessionEventNotification");
            }
        }
        Some("response") => {
            if let Some(rows) = value.get_mut("result").and_then(Value::as_array_mut) {
                for row in rows {
                    if row["role"] == "assistant" && row["transcript_rowid"].is_u64() {
                        if let Some(content) = row.get_mut("content") {
                            canonical_json_string(content, |message| {
                                matches!(message["type"].as_str(), Some("system" | "assistant" | "result"))
                                  && message["session_id"].is_string()
                            });
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn canonical_json_string(value: &mut Value, expected_shape: impl FnOnce(&Value) -> bool) {
    if let Some(parsed) = value.as_str().and_then(|text| serde_json::from_str::<Value>(text).ok()) {
        if expected_shape(&parsed) {
            *value = Value::String(canonical_string(&parsed));
        }
    }
}

pub fn channel_id(value: &Value) -> Option<i64> {
    if kind(value) == Some("channel") {
        value["id"].as_i64()
    } else {
        None
    }
}

fn visit_channels(value: &mut Value, visit: &mut impl FnMut(i64) -> i64) {
    match value {
        Value::String(text) => {
            if let Some(id) = text.strip_prefix(CHANNEL_ARG).and_then(|id| id.parse().ok()) {
                *text = format!("{CHANNEL_ARG}{}", visit(id));
            }
        }
        Value::Object(fields) => {
            let mut keys: Vec<_> = fields.keys().cloned().collect();
            keys.sort_unstable();
            for key in keys {
                visit_channels(fields.get_mut(&key).expect("a key of this object"), visit);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|child| visit_channels(child, visit)),
        _ => {}
    }
}

pub fn canonical_channels(invoke: &mut Value) -> Vec<i64> {
    if kind(invoke) != Some("invoke") {
        return Vec::new();
    }
    let mut seen = Vec::new();
    if let Some(args) = invoke.get_mut("args") {
        visit_channels(args, &mut |id| match seen.iter().position(|other| *other == id) {
            Some(at) => at as i64,
            None => {
                let at = seen.len();
                seen.push(id);
                at as i64
            }
        });
    }
    seen
}

pub fn channel_ids(invoke: &Value) -> Vec<i64> {
    canonical_channels(&mut invoke.clone())
}

pub fn omit_diagnostics(value: &mut Value) {
    if kind(value) != Some("invoke") {
        return;
    }
    match value["cmd"].as_str() {
        Some("submit_app_logs") => {
            if let Some(records) = value.pointer_mut("/args/records") {
                *records = Value::Array(Vec::new());
            }
        }
        Some("set_sentry_user_context") => {
            value["args"] = serde_json::json!({});
        }
        _ => {}
    }
}

pub fn normalize_shell_environment_id(value: &mut Value) {
    if kind(value) != Some("invoke") || value["cmd"] != "execute_shell_command_cancellable" {
        return;
    }
    let Some(Value::String(id)) = value.pointer_mut("/args/id") else { return };
    if id.strip_prefix("user-shell-env-").is_some_and(timestamp_ordinal) {
        *id = "user-shell-env".into();
    }
}

fn timestamp_ordinal(value: &str) -> bool {
    value.split_once('-').is_some_and(|(timestamp, ordinal)| {
        timestamp.len() == 13 && timestamp.bytes().all(|byte| byte.is_ascii_digit())
            && !ordinal.is_empty() && ordinal.bytes().all(|byte| byte.is_ascii_digit())
    })
}

pub fn normalize_keychain_cache_write(value: &mut Value) {
    if kind(value) != Some("invoke") || value["cmd"] != "set_keychain_setting" {
        return;
    }
    let cached_user = match value["args"]["key"].as_str() {
        Some("cached_user_data") => true,
        Some("roundhouse_credentials") => false,
        _ => return,
    };
    let Some(Value::String(data)) = value.pointer_mut("/args/value") else { return };
    let fixture = data.starts_with("fx-conductor-keychain-");
    let cache = serde_json::from_str::<Value>(data).is_ok_and(|cache| {
        if cached_user {
            return cache["apiToken"].is_string() && cache["userData"].is_object();
        }
        cache.as_object().is_some_and(|origins| !origins.is_empty() && origins.iter().all(|(origin, credentials)| {
            (origin.starts_with("https://") || origin.starts_with("http://"))
                && credentials["apiToken"].is_string()
                && credentials["accessToken"].is_string()
                && credentials["accessTokenExpiresAtMs"].is_i64()
                && credentials["refreshToken"].is_string()
        }))
    });
    if fixture || cache {
        *data = if cached_user { "cached-user-fixture" } else { "roundhouse-credentials-fixture" }.into();
    }
}

fn sidecar_message(value: &Value, pointer: &str) -> Option<Value> {
    let line = value.pointer(pointer)?.as_str()?;
    let message: Value = serde_json::from_str(line).ok()?;
    (message["jsonrpc"] == "2.0" && message["id"].is_i64()).then_some(message)
}

fn sidecar_request(value: &Value) -> Option<Value> {
    if kind(value) != Some("invoke") || value["cmd"] != "rpc_to_sidecar" {
        return None;
    }
    let message = sidecar_message(value, "/args/line")?;
    message["method"].is_string().then_some(message)
}

fn sidecar_response(value: &Value) -> Option<Value> {
    if kind(value) != Some("event") || value["event"] != "rpc_from_sidecar" {
        return None;
    }
    let message = sidecar_message(value, "/payload/line")?;
    (message.get("result").is_some() || message.get("error").is_some()).then_some(message)
}

pub fn sidecar_request_id(value: &Value) -> Option<i64> {
    sidecar_request(value)?["id"].as_i64()
}

pub(super) fn artifact_comment_ids(value: &Value) -> Option<Vec<String>> {
    let request = sidecar_request(value)?;
    if request["method"] != "artifactsSetVersionComments" {
        return None;
    }
    request["params"]["comments"].as_array()?.iter()
        .map(|comment| comment["id"].as_str().filter(|id| super::bindings::is_uuid(id)).map(str::to_owned))
        .collect()
}

pub fn sidecar_reply_id(value: &Value) -> Option<i64> {
    sidecar_response(value)?["id"].as_i64()
}

pub fn normalize_sidecar_request_id(value: &mut Value) {
    if let Some(mut message) = sidecar_request(value) {
        message["id"] = json!(0);
        value["args"]["line"] = json!(canonical_string(&message));
    }
}

fn sidecar_call(value: &Value) -> Option<Value> {
    if kind(value) != Some("invoke") || value["cmd"] != "rpc_to_sidecar" {
        return None;
    }
    let message: Value = serde_json::from_str(value["args"]["line"].as_str()?).ok()?;
    (message["jsonrpc"] == "2.0" && message["method"].is_string()
        && (message["method"] == message["params"]["type"]
            || (message["method"] == "steer" && message["params"]["type"] == "query"))
        && message["params"]["id"].is_string())
        .then_some(message)
}

pub(super) fn bind_query_workspace_name(value: &mut Value, bindings: &super::bindings::Bindings) {
    let Some(mut message) = sidecar_call(value) else { return };
    if message["method"] != "query" { return }
    let Some(Value::String(name)) = message.pointer_mut("/params/options/conductorEnv/CONDUCTOR_WORKSPACE_NAME") else { return };
    let recorded = bindings.text(name);
    if recorded != *name {
        *name = recorded;
        value["args"]["line"] = json!(canonical_string(&message));
    }
}

pub(super) fn end_checkpoint_ref_probe(value: &Value) -> Option<(&str, &str)> {
    if kind(value) != Some("invoke") || value["cmd"] != "execute_shell_command" {
        return None;
    }
    let resource = value["args"]["resourceCommand"].as_str()?.strip_prefix("cd \"")?;
    let (repository, reference) = resource.split_once("\" && git -c core.quotePath=false show-ref --verify --quiet 'refs/conductor-checkpoints/")?;
    Some((repository, end_checkpoint_id(reference.strip_suffix('\'')?)?))
}

pub(super) fn restore_end_checkpoint(value: &Value) -> Option<(&str, &str)> {
    if kind(value) != Some("invoke") || value["cmd"] != "execute_shell_command" {
        return None;
    }
    let resource = value["args"]["resourceCommand"].as_str()?.strip_prefix("cd '")?;
    let (destination, helper) = resource.split_once("' && '")?;
    let (_, reference) = helper.split_once("/checkpointer.sh' restore '")?;
    Some((destination, end_checkpoint_id(reference.strip_suffix('\'')?)?))
}

fn end_checkpoint_id(reference: &str) -> Option<&str> {
    let (session, turn) = reference.strip_prefix("session-")?.strip_suffix("-end")?.split_once("-turn-")?;
    (super::bindings::is_uuid(session) && super::bindings::is_uuid(turn)).then_some(reference)
}

pub(super) fn end_checkpoint_created(value: &Value) -> Option<String> {
    if kind(value) != Some("event") || value["event"] != "rpc_from_sidecar" {
        return None;
    }
    let line = value["payload"]["line"].as_str()?;
    if !line.contains("\"checkpointCreated\"") {
        return None;
    }
    let message: Value = serde_json::from_str(line).ok()?;
    let event = &message["params"]["event"];
    if message["method"] != "sessionEventNotification" || event["type"] != "checkpointCreated" || event["checkpointType"] != "end" {
        return None;
    }
    event["checkpointId"].as_str().map(str::to_owned)
}

pub(super) fn query_turn(value: &Value) -> Option<String> {
    let message = sidecar_call(value)?;
    if message["method"] != "query" { return None }
    Some(message["params"]["options"]["turnId"].as_str()?.to_owned())
}

pub(super) fn cancel_target(value: &Value) -> Option<(String, Option<String>)> {
    let message = sidecar_call(value)?;
    if message["method"] != "cancel" { return None }
    let params = &message["params"];
    Some((params["id"].as_str()?.to_owned(), params["turnId"].as_str().map(str::to_owned)))
}

pub(super) fn query_chat(value: &Value) -> Option<String> {
    let message = sidecar_call(value)?;
    if message["method"] != "query" {
        return None;
    }
    message["params"]["id"].as_str().map(str::to_owned)
}

pub(super) enum SidecarBoundary {
    Query(String),
    Request(i64, String),
    Answer(i64),
    Progress(String),
    PlanRequest(String),
    PlanEntered(String),
}

pub(super) fn sidecar_boundary(value: &Value) -> Option<SidecarBoundary> {
    let (client, line) = match kind(value) {
        Some("invoke") if value["cmd"] == "rpc_to_sidecar" => (true, value["args"]["line"].as_str()?),
        Some("event") if value["event"] == "rpc_from_sidecar" => (false, value["payload"]["line"].as_str()?),
        _ => return None,
    };
    let message: Value = serde_json::from_str(line).ok()?;
    if message["jsonrpc"] != "2.0" {
        return None;
    }
    let params = &message["params"];
    match (client, message["method"].as_str()) {
        (true, Some("query")) => Some(SidecarBoundary::Query(params["id"].as_str()?.to_owned())),
        (true, Some("updatePermissionMode")) if params["permissionMode"] == "plan" => {
            Some(SidecarBoundary::PlanRequest(params["id"].as_str()?.to_owned()))
        }
        (true, None) if message.get("result").is_some() || message.get("error").is_some() => {
            Some(SidecarBoundary::Answer(message["id"].as_i64()?))
        }
        (false, Some("toolApproval" | "askUserQuestion")) => {
            Some(SidecarBoundary::Request(message["id"].as_i64()?, params["sessionId"].as_str()?.to_owned()))
        }
        (false, Some("enterPlanModeNotification")) => {
            Some(SidecarBoundary::PlanEntered(params["id"].as_str()?.to_owned()))
        }
        (false, Some("sessionStateNotification"))
            if params["updatedConfig"].as_object().is_some_and(|config| config.len() == 1)
                && params["updatedConfig"]["collaborationMode"] == "plan" =>
        {
            Some(SidecarBoundary::PlanEntered(params["id"].as_str()?.to_owned()))
        }
        (false, Some("sessionEventNotification" | "sessionStatusNotification" | "sessionStateNotification" | "queryError")) => {
            Some(SidecarBoundary::Progress(params["id"].as_str()?.to_owned()))
        }
        _ => None,
    }
}

pub(super) fn steer_message(value: &Value) -> Option<(String, String)> {
    let message = sidecar_call(value)?;
    if message["method"] != "steer" {
        return None;
    }
    let params = &message["params"];
    Some((params["id"].as_str()?.to_owned(), params["options"]["userMessageId"].as_str()?.to_owned()))
}

pub(super) fn echoed_user_message(value: &Value) -> Option<(String, String)> {
    if kind(value) != Some("event") || value["event"] != "rpc_from_sidecar" {
        return None;
    }
    let message: Value = serde_json::from_str(value["payload"]["line"].as_str()?).ok()?;
    let params = &message["params"];
    if message["jsonrpc"] != "2.0" || message["method"] != "sessionEventNotification" || params["event"]["type"] != "userMessage" {
        return None;
    }
    Some((params["id"].as_str()?.to_owned(), params["event"]["id"].as_str()?.to_owned()))
}

pub(super) fn user_abort_chat(value: &Value) -> Option<String> {
    if kind(value) != Some("event") || value["event"] != "rpc_from_sidecar" {
        return None;
    }
    let message: Value = serde_json::from_str(value["payload"]["line"].as_str()?).ok()?;
    let params = &message["params"];
    let reason = match message["method"].as_str()? {
        "queryError" => &params["error"],
        "sessionStateNotification" => &params["updatedLiveState"]["error"],
        _ => return None,
    };
    (message["jsonrpc"] == "2.0" && reason == "aborted by user")
        .then(|| params["id"].as_str().map(str::to_owned)).flatten()
}

pub(super) fn idle_status_chat(value: &Value) -> Option<String> {
    if kind(value) != Some("event") || value["event"] != "rpc_from_sidecar" {
        return None;
    }
    let message: Value = serde_json::from_str(value["payload"]["line"].as_str()?).ok()?;
    if message["jsonrpc"] != "2.0" || message["method"] != "sessionStatusNotification"
        || message["params"]["status"] != "idle"
    {
        return None;
    }
    message["params"]["id"].as_str().map(str::to_owned)
}

pub(super) fn normalize_sidecar_trace(value: &mut Value) {
    let Some(mut message) = sidecar_call(value) else { return };
    let trace_field = match message["method"].as_str() {
        Some("cancel") => "/params/traceparent",
        Some("query" | "steer") => "/params/options/traceparent",
        _ => return,
    };
    let Some(field) = message.pointer_mut(trace_field) else { return };
    let Some(trace) = field.as_str() else { return };
    let parts: Vec<_> = trace.split('-').collect();
    if let ["00", trace_id, span_id, flags] = parts.as_slice() {
        let hex = |part: &str, length| part.len() == length && part.bytes().all(|byte| byte.is_ascii_hexdigit());
        if hex(trace_id, 32) && hex(span_id, 16) && hex(flags, 2) {
            *field = json!(format!("00-<trace>-<span>-{flags}"));
        }
    }
    value["args"]["line"] = json!(canonical_string(&message));
}

pub(super) fn history_lookup_values(value: &Value) -> Option<(&str, Value)> {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|select" {
        return None;
    }
    let sql = value["args"]["query"].as_str()?.trim_start();
    if !sql.starts_with("WITH requested_ids AS MATERIALIZED (")
        || !sql.contains("json_each(?)")
        || !sql.contains("FROM session_messages")
    {
        return None;
    }
    let (identities, sessions) = value["args"]["values"].as_array()?.split_first()?;
    let chat = sessions.first()?.as_str()?;
    if sessions.len() != 7 || !super::bindings::is_uuid(chat)
        || !sessions.iter().all(|arg| arg.as_str() == Some(chat))
    {
        return None;
    }
    let identities: Value = serde_json::from_str(identities.as_str()?).ok()?;
    identities.is_array().then(|| (sql, json!([identities, chat])))
}

pub(super) fn project_history_ids(reply: &mut Value, bindings: &super::bindings::Bindings) {
    if kind(reply) != Some("response") || bindings.is_empty() {
        return;
    }
    let Some(rows) = reply["result"].as_array_mut() else { return };
    for row in rows {
        for field in ["id", "session_id", "turn_id", "sdk_message_id", "last_assistant_message_id"] {
            if let Some(Value::String(id)) = row.get_mut(field) {
                *id = bindings.text(id);
            }
        }
    }
}

pub(super) fn normalize_workspace_session_read(value: &mut Value) {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|select" {
        return;
    }
    let args = &mut value["args"];
    let Some(sql) = args["query"].as_str() else { return };
    let Some([first, second]) = args["values"].as_array().map(Vec::as_slice) else { return };
    let workspace_read = sql.starts_with("SELECT * FROM sessions WHERE (workspace_id IN (?,?)) AND NOT EXISTS (");
    let cache_read = args["db"] == "sqlite:cache.db" && sql == "SELECT * FROM sessions WHERE workspace_id IN (?,?)";
    if first.is_string() && first == second && (workspace_read || cache_read) {
        args["query"] = json!(sql.replacen("IN (?,?)", "IN (?)", 1));
        args["values"].as_array_mut().expect("query args are an array").truncate(1);
    }
}

pub(super) fn outbox_snapshot_chat(value: &Value) -> Option<&str> {
    const QUERY: &str = "SELECT * FROM session_messages_outbox WHERE session_id = ? ORDER BY COALESCE(queue_order, 0) ASC, created_at ASC, message_id ASC";
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|select"
        || !value["args"]["query"].as_str()?.split_whitespace().eq(QUERY.split_whitespace())
    {
        return None;
    }
    let [chat] = value["args"]["values"].as_array()?.as_slice() else { return None };
    chat.as_str()
}

pub(super) fn inserted_outbox_message(value: &Value) -> Option<(&str, &str)> {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|execute" {
        return None;
    }
    let (insert, columns) = value["args"]["query"].as_str()?.split_once('(')?;
    let (columns, _) = columns.split_once(')')?;
    if !insert.split_whitespace().eq(["INSERT", "OR", "IGNORE", "INTO", "session_messages_outbox"])
        || !columns.split(',').map(str::trim).take(2).eq(["message_id", "session_id"])
    {
        return None;
    }
    Some((value["args"]["values"][1].as_str()?, value["args"]["values"][0].as_str()?))
}

pub(super) fn outbox_pause_chat(value: &Value) -> Option<&str> {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|select"
        || !value["args"]["query"].as_str()?.split_whitespace().eq(
            "SELECT paused_at FROM session_messages_outbox_state WHERE session_id = ?".split_whitespace())
    {
        return None;
    }
    let [chat] = value["args"]["values"].as_array()?.as_slice() else { return None };
    chat.as_str()
}

pub(super) fn updated_outbox_pause(value: &Value) -> Option<(&str, &str)> {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|execute" {
        return None;
    }
    let sql = value["args"]["query"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
    if sql != "INSERT OR REPLACE INTO session_messages_outbox_state ( session_id, paused_at, updated_at ) VALUES (?, ?, ?)"
        && sql != "INSERT OR REPLACE INTO session_messages_outbox_state (session_id, paused_at, updated_at) VALUES (?, ?, ?)"
    {
        return None;
    }
    let [chat, paused, _] = value["args"]["values"].as_array()?.as_slice() else { return None };
    Some((chat.as_str()?, if paused.is_null() { "active" } else { "paused" }))
}

pub(super) fn updated_outbox_field(value: &Value) -> Option<(&str, &'static str, &Value)> {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|execute" {
        return None;
    }
    let sql = value["args"]["query"].as_str()?.split_whitespace();
    let args = value["args"]["values"].as_array()?.as_slice();
    match args {
        [state, message] if sql.clone().eq("UPDATE session_messages_outbox SET state = ? WHERE message_id = ?".split_whitespace()) => {
            Some((message.as_str()?, "state", state))
        }
        [state, _, _, _, message] if sql.clone().eq("UPDATE session_messages_outbox SET state = ?, send_attempt_count = ?, next_send_attempt_at = ?, last_error = ? WHERE message_id = ?".split_whitespace()) => {
            Some((message.as_str()?, "state", state))
        }
        [mode, message] if sql.clone().eq("UPDATE session_messages_outbox SET mode = ? WHERE message_id = ?".split_whitespace()) => {
            Some((message.as_str()?, "mode", mode))
        }
        [order, message] if sql.clone().eq("UPDATE session_messages_outbox SET queue_order = ? WHERE message_id = ?".split_whitespace()) => {
            Some((message.as_str()?, "queue_order", order))
        }
        [payload, _, _, _, _, message] if sql.eq("UPDATE session_messages_outbox SET delivery_payload = ?, state = ?, send_attempt_count = ?, next_send_attempt_at = ?, last_error = ? WHERE message_id = ?".split_whitespace()) => {
            Some((message.as_str()?, "delivery_payload", payload))
        }
        _ => None,
    }
}

pub(super) fn deleted_outbox_message(value: &Value) -> Option<&str> {
    const QUERY: &str = "DELETE FROM session_messages_outbox WHERE message_id = ?";
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|execute"
        || !value["args"]["query"].as_str()?.split_whitespace().eq(QUERY.split_whitespace())
    {
        return None;
    }
    let [message] = value["args"]["values"].as_array()?.as_slice() else { return None };
    message.as_str()
}

pub(super) fn inserted_chat(value: &Value) -> Option<&str> {
    if kind(value) != Some("invoke") || value["cmd"] != "plugin:sql|execute"
        || !value["args"]["query"].as_str()?.starts_with("INSERT INTO sessions (id, workspace_id, status,")
    {
        return None;
    }
    value["args"]["values"][0].as_str().filter(|id| super::bindings::is_uuid(id))
}

pub(super) fn inserted_chat_creation(value: &Value) -> Option<&str> {
    let (columns, select) = value["args"]["query"].as_str()?.split_once(')')?;
    if !columns.ends_with("feed_offset, created_at, updated_at")
        || !select.trim_start().starts_with("SELECT ?, ?, 'idle', NULL, NULL, NULL, ?, ?, ?, ?, ?, ?, ?, ?, -1, ?, ?")
    {
        return None;
    }
    let time = value["args"]["values"][10].as_str()?;
    time::OffsetDateTime::parse(time, &time::format_description::well_known::Rfc3339).ok()?;
    (value["args"]["values"][11] == time).then_some(time)
}

pub(super) fn is_chat_row_read(value: &Value) -> bool {
    kind(value) == Some("invoke") && value["cmd"] == "plugin:sql|select"
        && value["args"]["db"] == "sqlite:conductor.db"
        && value["args"]["query"].as_str()
            .and_then(|query| query.strip_prefix("SELECT * FROM sessions WHERE ("))
            .is_some_and(|filter| filter.starts_with("id = ?)") || filter.starts_with("id IN ("))
}

pub(super) fn project_chat_creation(reply: &mut Value, times: &HashMap<String, (String, String)>) {
    if kind(reply) != Some("response") || reply["ok"] != true {
        return;
    }
    let Some(rows) = reply["result"].as_array_mut() else { return };
    for row in rows {
        let Some((recorded, live)) = row["id"].as_str().and_then(|chat| times.get(chat)) else { continue };
        if row["created_at"] == recorded.as_str() {
            row["created_at"] = json!(live);
            if row["updated_at"] == recorded.as_str() {
                row["updated_at"] = json!(live);
            }
        }
    }
}

pub fn rebind_sidecar_reply(value: &mut Value, recorded: i64, live: i64) {
    if let Some(mut message) = sidecar_response(value).filter(|message| message["id"] == recorded) {
        if recorded != live {
            message["id"] = json!(live);
            value["payload"]["line"] = json!(message.to_string());
        }
    }
}


pub fn shell_environment_request_id(value: &Value) -> Option<i64> {
    if kind(value) == Some("invoke") && value["cmd"] == "execute_shell_command_cancellable"
        && value["args"]["command"].as_str()?.contains(SHELL_ENV_DELIMITER)
    {
        value["id"].as_i64()
    } else {
        None
    }
}

pub fn omit_shell_environment(value: &mut Value) {
    if let Some(stdout) = value.pointer_mut("/result/stdout") {
        let has_markers = stdout.as_str().is_some_and(|text| text.matches(SHELL_ENV_DELIMITER).count() >= 2);
        *stdout = if has_markers {
            json!(format!("{SHELL_ENV_DELIMITER}\nPATH=/usr/bin:/bin\n{SHELL_ENV_DELIMITER}\n"))
        } else {
            json!("")
        };
    }
    if let Some(stderr) = value.pointer_mut("/result/stderr") {
        *stderr = json!("");
    }
}

pub fn normalize_shell_exports(value: &mut Value) {
    if kind(value) != Some("invoke")
        || !matches!(value["cmd"].as_str(), Some("execute_shell_command" | "execute_shell_command_cancellable"))
    {
        return;
    }
    let Some(resource) = value["args"]["resourceCommand"].as_str().filter(|resource| !resource.is_empty()) else { return };
    let worktree_list = resource.strip_prefix("cd \"")
        .and_then(|command| command.strip_suffix("\" && git worktree list --porcelain"))
        .is_some_and(|path| !path.is_empty() && !path.contains('"'));
    let Some(command) = value["args"]["command"].as_str() else { return };
    let mut body = command;
    while let Some(export) = body.strip_prefix("export ") {
        let Some((name, quoted)) = export.split_once("='") else { break };
        let Some((literal, rest)) = quoted.split_once("' && ") else { break };
        if literal.contains('\'') {
            break;
        }
        let standard = matches!(name, "PATH" | "HOME" | "LANG" | "LC_ALL" | "LC_CTYPE");
        let local_socket = name == "SSH_AUTH_SOCK" && worktree_list && rest == resource
            && literal.strip_prefix("/private").unwrap_or(literal)
                .strip_prefix("/var/run/com.apple.launchd.")
                .and_then(|socket| socket.strip_suffix("/Listeners"))
                .is_some_and(|login| !login.is_empty() && login.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        if !standard && !local_socket {
            break;
        }
        body = rest;
    }
    if body != command && !body.is_empty() {
        value["args"]["command"] = json!(body);
    }
    if value["cmd"] == "execute_shell_command_cancellable"
        && value["args"]["id"].as_str().is_some_and(timestamp_ordinal)
    {
        value["args"]["id"] = json!("shell-resource");
    }
}

fn workspace_branch_rename(command: &str) -> Option<(&str, &str, &str)> {
    let (directory, refs) = command.strip_prefix("cd \"")?.split_once("\" && git branch -m '")?;
    let (previous, renamed) = refs.split_once("' '")?;
    Some((directory, previous, renamed.strip_suffix('\'')?))
}

pub(super) fn workspace_branch_change(invoke: &Value) -> Option<(&str, &str, &str)> {
    if kind(invoke) != Some("invoke") || invoke["cmd"] != "execute_shell_command" {
        return None;
    }
    workspace_branch_rename(invoke["args"]["resourceCommand"].as_str()?)
}

pub(super) fn renamed_workspace_branch(invoke: &Value) -> Option<&str> {
    workspace_branch_change(invoke).map(|(_, _, branch)| branch)
}

pub(super) fn workspace_branch_probe(invoke: &Value) -> Option<&str> {
    if kind(invoke) != Some("invoke") || invoke["cmd"] != "execute_shell_command" {
        return None;
    }
    invoke["args"]["resourceCommand"].as_str()?.strip_prefix("cd \"")?
        .strip_suffix("\" && git -c core.quotePath=false branch --show-current")
}

pub(super) fn bind_workspace_branch_tail(raw: &Value, request: &mut Value, bindings: &super::bindings::Bindings) -> Option<()> {
    if kind(raw) != Some("invoke") || raw["cmd"] != "execute_shell_command" {
        return None;
    }
    let body = raw["args"]["resourceCommand"].as_str()?;
    let (directory, head, tail) = if let Some(body) = body.strip_prefix("cd '") {
        let (directory, tool) = body.split_once("' && '")?;
        let (_, head) = tool.split_once("/bin/gh' pr list --head '")?;
        let tail = "' --state all --json state";
        (directory, head.strip_suffix(tail)?, tail)
    } else {
        let (directory, _, renamed) = workspace_branch_rename(body)?;
        (directory, renamed, "'")
    };
    let (name, suffix) = head.split_once('/')?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
        return None;
    }

    let recorded_directory = bindings.text(directory);
    let recorded_name = bindings.text(name);
    if recorded_directory == directory || recorded_name == name
        || directory.rsplit('/').next() != Some(name)
        || recorded_directory.rsplit('/').next() != Some(recorded_name.as_str())
    {
        return None;
    }

    let live_end = format!("'{name}/{suffix}{tail}");
    let recorded_end = format!("'{recorded_name}/{suffix}{tail}");
    for field in ["resourceCommand", "command"] {
        let command = request["args"][field].as_str()?;
        if let Some(prefix) = command.strip_suffix(&live_end) {
            request["args"][field] = json!(format!("{prefix}{recorded_end}"));
        }
    }
    Some(())
}

pub(super) struct WorkspaceIdentity<'a> {
    local_id: &'a str,
    pub(super) name: &'a str,
    pub(super) branch: &'a str,
    path: &'a str,
    parent: &'a str,
}

pub(super) struct WorkspaceRefProbe<'a> {
    pub(super) repository: &'a str,
    pub(super) branch: &'a str,
    pub(super) origin: bool,
}

impl<'a> WorkspaceRefProbe<'a> {
    pub(super) fn from_invoke(invoke: &'a Value) -> Option<Self> {
        if kind(invoke) != Some("invoke") || invoke["cmd"] != "execute_shell_command" {
            return None;
        }
        let command = invoke["args"]["resourceCommand"].as_str()?.strip_prefix("cd \"")?;
        let (repository, reference) = command.split_once("\" && git -c core.quotePath=false show-ref --verify --quiet '")?;
        let reference = reference.strip_suffix('\'')?;
        let (origin, branch) = match reference.strip_prefix("refs/heads/") {
            Some(branch) => (false, branch),
            None => (true, reference.strip_prefix("refs/remotes/origin/")?),
        };
        let (name, suffix) = branch.split_once('/').unwrap_or((branch, ""));
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || (branch.contains('/') && (suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')))
        {
            return None;
        }
        Some(Self { repository, branch, origin })
    }

    pub(super) fn bind_renamed_ref(&self, invoke: &mut Value, bindings: &super::bindings::Bindings) {
        let Some((name, suffix)) = self.branch.split_once('/') else { return };
        let recorded_name = bindings.text(name);
        if recorded_name == name || bindings.text(self.repository).rsplit('/').next() != Some(recorded_name.as_str()) {
            return;
        }
        let live_tail = format!("{}'", self.branch);
        let recorded_tail = format!("{recorded_name}/{suffix}'");
        for field in ["resourceCommand", "command"] {
            if let Some(prefix) = invoke["args"][field].as_str().and_then(|command| command.strip_suffix(&live_tail)) {
                invoke["args"][field] = json!(format!("{prefix}{recorded_tail}"));
            }
        }
    }

    pub(super) fn mask(&self, invoke: &mut Value) -> Option<()> {
        let suffix = format!("{}'", self.branch);
        for field in ["resourceCommand", "command"] {
            let prefix = invoke["args"][field].as_str()?.strip_suffix(&suffix)?;
            invoke["args"][field] = json!(format!("{prefix}<generated-ref>'"));
        }
        Some(())
    }
}

impl<'a> WorkspaceIdentity<'a> {
    pub(super) fn from_insert(invoke: &'a Value) -> Option<Self> {
        const COLUMNS: &str = "INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path";
        let remaining = invoke["args"]["query"].as_str()?.strip_prefix(COLUMNS)?;
        if invoke["cmd"] != "plugin:sql|execute" || !remaining.trim_start().starts_with([',', ')']) {
            return None;
        }
        let values = &invoke["args"]["values"];
        let (name, branch, path) = (values[3].as_str()?, values[6].as_str()?, values[13].as_str()?);
        let (prefix, suffix) = branch.split_once('/')?;
        let (parent, directory) = path.rsplit_once('/')?;
        let ref_part = |value: &str| !value.is_empty() && value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        let new_workspace = name == prefix && values[7] == branch && suffix.bytes().all(|b| b != b'-');
        let fork = name != prefix && ref_part(prefix) && values[7].is_null() && values[10].is_null();
        (name == directory && ref_part(name) && ref_part(suffix) && (new_workspace || fork))
            .then_some(Self { local_id: values[0].as_str()?, name, branch, path, parent })
    }

    pub(super) fn is_fork(&self) -> bool {
        self.branch.split_once('/').is_some_and(|(source, _)| source != self.name)
    }

    pub(super) fn accepts_branch(&self, live: &Self, bindings: &super::bindings::Bindings) -> bool {
        if self.is_fork() != live.is_fork() {
            return false;
        }
        if !self.is_fork() {
            return true;
        }
        let (source, suffix) = self.branch.split_once('/').expect("validated branch");
        let (live_source, live_suffix) = live.branch.split_once('/').expect("validated branch");
        suffix == live_suffix && source == bindings.text(live_source)
    }

    pub(super) fn mask(&self, invoke: &mut Value) {
        let values = &mut invoke["args"]["values"];
        values[3] = json!("<workspace-name>");
        values[6] = json!("<workspace-branch>");
        values[7] = json!("<workspace-branch>");
        values[13] = json!(format!("{}/<workspace-name>", self.parent));
    }

    pub(super) fn agrees_with(&self, other: &Self, bindings: &super::bindings::Bindings) -> bool {
        bindings.text(self.name) == other.name && bindings.text(self.branch) == other.branch
    }

    pub(super) fn bind(&self, other: &Self, bindings: &mut super::bindings::Bindings) {
        bindings.bind_whole(self.local_id, other.local_id);
        bindings.bind_whole(self.name, other.name);
        bindings.bind(self.branch, other.branch);
        bindings.bind(self.path, other.path);
    }
}
