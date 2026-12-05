//! Traffic as cassette interactions: one per HTTP exchange, one per socket with every frame in wire order. Values are kept whole,
//! so the result is only fit for a file after `sanitize`.
use super::traffic::{Event, Headers};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use mimic_core::cassette::{Dir, Interaction, Outcome, Status, Step, StepKind};
use mimic_core::wire::{raw_steps, WireEvent};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub const OP_HTTP: &str = "http";
pub const OP_WS: &str = "ws";
pub const CHANNEL_HTTP: &str = "http";
pub const CHANNEL_WS: &str = "ws";
pub const CHANNEL_OPEN: &str = "ws:open";
pub const CHANNEL_CLOSE: &str = "ws:close";

pub fn route(target: &str) -> &str {
    target.split(['?', '#']).next().unwrap_or("")
}

fn header_pairs(headers: &Headers) -> Value {
    Value::Array(headers.iter().map(|(k, v)| json!([k, v])).collect())
}

/// A body as text when it is text, else whole as base64 beside a null `body`.
fn message(mut fields: Map<String, Value>, headers: &Headers, body: &[u8]) -> Value {
    fields.insert("headers".into(), header_pairs(headers));
    match std::str::from_utf8(body) {
        Ok("") => fields.insert("body".into(), Value::Null),
        Ok(text) => fields.insert("body".into(), json!(text)),
        Err(_) => {
            fields.insert("body".into(), Value::Null);
            fields.insert("body_b64".into(), json!(STANDARD.encode(body)))
        }
    };
    Value::Object(fields)
}

fn step(dir: Dir, payload: Value) -> Step {
    Step { dir, channel: Some(CHANNEL_HTTP.into()), kind: StepKind::Json, rid: None, len: None, payload }
}

fn call(method: &str, target: &str, headers: &Headers, body: &[u8]) -> Step {
    let mut fields = Map::new();
    fields.insert("method".into(), json!(method));
    fields.insert("path".into(), json!(target));
    step(Dir::Call, message(fields, headers, body))
}

pub fn ret(status: u16, headers: &Headers, body: &[u8]) -> Step {
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    step(Dir::Ret, message(fields, headers, body))
}

fn exchange(seq: u64, input: Value, method: &str, target: &str, first: Step) -> (u64, Interaction) {
    let unanswered = Outcome { status: Status::Error, code: Some("no-answer".into()), reference_accepts: None };
    let it = Interaction {
        id: String::new(),
        row: Some(format!("http:{method} {}", route(target))),
        op: Some(OP_HTTP.into()),
        input,
        steps: vec![first],
        effects: Vec::new(),
        outcome: unanswered,
        tags: Vec::new(),
    };
    (seq, it)
}

/// The interactions of a run, in the order their first event was seen. Ids are `h0001…` for exchanges and `c01…` for sockets.
pub fn interactions(events: &[Event]) -> Vec<Interaction> {
    interactions_with_timing(events, &[])
}

pub fn interactions_with_timing(events: &[Event], elapsed_ms: &[u64]) -> Vec<Interaction> {
    let mut out: Vec<(u64, Interaction)> = Vec::new();
    let mut exchanges: BTreeMap<u32, usize> = BTreeMap::new();
    let mut sockets: BTreeMap<u32, (usize, Vec<WireEvent>)> = BTreeMap::new();
    let mut socket_times: BTreeMap<u32, Vec<u64>> = BTreeMap::new();
    for (i, event) in events.iter().enumerate() {
        let seq = i as u64 + 1;
        let timestamp = elapsed_ms.get(i).copied();
        if let Some(ms) = timestamp {
            match event {
                Event::WsOpen { connection, .. } | Event::WsFrame { connection, .. } | Event::WsClose { connection, .. } => {
                    socket_times.entry(*connection).or_default().push(ms);
                }
                _ => {}
            }
        }
        match event {
            Event::HttpRequest { exchange: e, method, target, headers, body } => {
                exchanges.insert(*e, out.len());
                out.push(exchange(seq, json!({"seq": seq, "exchange": format!("e{e}")}), method, target, call(method, target, headers, body)));
            }
            Event::HttpResponse { exchange: e, status, headers, body } => {
                if let Some(at) = exchanges.remove(e) {
                    out[at].1.steps.push(ret(*status, headers, body));
                    out[at].1.outcome = Outcome::default();
                }
            }
            Event::WsRefused { connection, target, status, body } => {
                let input = json!({"seq": seq, "connection": format!("c{connection}"), "upgrade": true});
                let (seq, mut it) = exchange(seq, input, "GET", target, call("GET", target, &Vec::new(), &[]));
                it.steps.push(ret(*status, &Vec::new(), body));
                it.outcome = Outcome::default();
                out.push((seq, it));
            }
            Event::WsOpen { connection, target, status } => {
                let it = Interaction {
                    id: String::new(),
                    row: Some(format!("ws:{}", route(target))),
                    op: Some(OP_WS.into()),
                    input: json!({"seq": seq, "connection": format!("c{connection}")}),
                    steps: Vec::new(),
                    effects: Vec::new(),
                    outcome: Outcome::default(),
                    tags: Vec::new(),
                };
                sockets.insert(*connection, (out.len(), vec![WireEvent::WsOpen { path: target.clone(), status: *status }]));
                out.push((seq, it));
            }
            Event::WsFrame { connection, direction, opcode, data } => {
                if let Some((_, seen)) = sockets.get_mut(connection) {
                    seen.push(WireEvent::Ws { dir: *direction, opcode: *opcode, data: data.clone() });
                }
            }
            Event::WsClose { connection, direction, code } => {
                if let Some((_, seen)) = sockets.get_mut(connection) {
                    seen.push(WireEvent::WsClose { dir: *direction, code: *code, reason: String::new() });
                }
            }
            Event::Failed { .. } => {}
        }
    }
    for (connection, (at, seen)) in &sockets {
        let interaction = &mut out[*at].1;
        interaction.steps = raw_steps(seen);
        if let Some(times) = socket_times.get(connection) {
            mark_conductor_replay(interaction, times);
        }
    }
    // A normal WebSocket close ends the session. A bare transport loss can continue immediately.
    for pair in events.windows(2) {
        let [Event::WsClose { connection: previous, direction: None, .. },
            Event::WsOpen { connection: replacement, target, .. }] = pair else { continue };
        let Some((previous, _)) = sockets.get(previous) else { continue };
        let Some((at, _)) = sockets.get(replacement) else { continue };
        let prior = &out[*previous].1;
        let mut closes = prior.steps.iter().filter(|step| step.channel.as_deref() == Some(CHANNEL_CLOSE));
        if closes.next().is_some() && closes.next().is_none()
            && prior.steps.first().is_some_and(|step| step.payload["path"] == target.as_str())
        {
            out[*at].1.input["reconnectFrom"] = prior.input["connection"].clone();
        }
    }
    out.sort_by_key(|(seq, _)| *seq);
    let (mut http, mut ws) = (0, 0);
    out.into_iter()
        .map(|(_, mut it)| {
            it.id = if it.op.as_deref() == Some(OP_WS) {
                ws += 1;
                format!("c{ws:02}")
            } else {
                http += 1;
                format!("h{http:04}")
            };
            it
        })
        .collect()
}

fn mark_conductor_replay(interaction: &mut Interaction, elapsed_ms: &[u64]) {
    if interaction.row.as_deref() != Some("ws:/v1/events") || interaction.steps.len() != elapsed_ms.len() {
        return;
    }
    let mut queries = BTreeMap::new();
    let mut previous = BTreeMap::new();
    let mut delays = Vec::new();
    let mut request_bindings = Vec::new();
    let mut workspace_inserts = Vec::new();
    for (step, (frame, ms)) in interaction.steps.iter().zip(elapsed_ms.iter().copied()).enumerate() {
        let payload = &frame.payload;
        if frame.dir == Dir::C2s && super::conductor::WorkspaceIdentity::from_insert(payload).is_some() {
            workspace_inserts.push(step);
            request_bindings.push(json!({"step": step, "path": "/args/values"}));
        }
        if frame.dir == Dir::C2s && payload["cmd"] == "plugin:sql|execute"
            && payload["args"]["query"].as_str()
                .and_then(|sql| sql.trim_start().strip_prefix("INSERT OR IGNORE INTO session_messages_outbox ("))
                .is_some_and(|columns| columns.trim_start().starts_with("message_id,"))
        {
            request_bindings.push(json!({"step": step, "path": "/args/values/0"}));
        }
        let line = match frame.dir {
            Dir::C2s if payload["cmd"] == "rpc_to_sidecar" => &payload["args"]["line"],
            Dir::S2c if payload["event"] == "rpc_from_sidecar" => &payload["payload"]["line"],
            _ => continue,
        };
        let Some(line) = line.as_str() else { continue };
        let Ok(envelope) = serde_json::from_str::<Value>(line) else { continue };
        let params = &envelope["params"];
        let Some(chat) = params["id"].as_str() else { continue };
        if frame.dir == Dir::C2s && envelope["method"] == "query" {
            if let Some(turn) = params["options"]["turnId"].as_str() {
                queries.insert(chat.to_owned(), (turn.to_owned(), step));
                request_bindings.push(json!({"step": step, "path": "/args/line"}));
            }
            continue;
        }
        let event = &params["event"];
        let turn = event["turnId"].as_str();
        let related = match envelope["method"].as_str() {
            Some("sessionStateNotification" | "sessionStatusNotification") => queries.contains_key(chat),
            Some("sessionEventNotification") => queries.get(chat).is_some_and(|(expected, _)| Some(expected.as_str()) == turn),
            _ => false,
        };
        if related {
            let (_, after) = queries.remove(chat).expect("related to a query");
            delays.push(json!({"step": step, "afterStep": after, "ms": 0}));
        }
        if envelope["method"] != "sessionEventNotification" || event["rawPayload"]["event"]["type"] != "item.completed" {
            continue;
        }
        let Some(turn) = turn else { continue };
        if let Some((after, earlier)) = previous.insert((chat.to_owned(), turn.to_owned()), (step, ms)) {
            let delay = ms.saturating_sub(earlier);
            if delay > 0 {
                delays.push(json!({"step": step, "afterStep": after, "ms": delay}));
            }
        }
    }
    if !delays.is_empty() {
        interaction.input["pushDelays"] = json!(delays);
    }
    if !request_bindings.is_empty() {
        interaction.input["requestBindings"] = json!(request_bindings);
    }
    if !workspace_inserts.is_empty() {
        interaction.input["workspaceInserts"] = json!(workspace_inserts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> Headers {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn records_the_gap_between_conductor_items_in_the_same_turn() {
        let notice = |method: &str, params: Value| {
            let line = json!({"method":method,"params":params}).to_string();
            let data = json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line}}).to_string().into_bytes();
            Event::WsFrame { connection: 1, direction: Dir::S2c, opcode: 1, data }
        };
        let item = |turn| notice("sessionEventNotification", json!({"id":"chat","event":{
            "turnId":turn,"rawPayload":{"event":{"type":"item.completed"}}
        }}));
        // Given two turns on the same socket with their item completions interleaved.
        let query = json!({"method":"query","params":{"id":"chat","options":{"turnId":"first"}}}).to_string();
        let invoke = json!({"type":"invoke","id":1,"cmd":"rpc_to_sidecar","args":{"line":query}});
        let insert = json!({"type":"invoke","id":2,"cmd":"plugin:sql|execute","args":{
            "query":"INSERT OR IGNORE INTO session_messages_outbox ( message_id, session_id ) VALUES (?, ?)",
            "values":["24b71d45-3f93-4c97-9435-c76d41472a52","chat"]
        }});
        let request = |value: Value| Event::WsFrame { connection: 1, direction: Dir::C2s, opcode: 1, data: value.to_string().into_bytes() };
        let events = [
            Event::WsOpen { connection: 1, target: "/v1/events".into(), status: 101 },
            request(insert),
            request(invoke),
            notice("sessionStateNotification", json!({"id":"chat"})),
            item("first"),
            item("other"),
            item("first"),
        ];

        // When the capture's monotonic times are recorded.
        let got = interactions_with_timing(&events, &[0, 20, 50, 90, 100, 150, 2600]);

        // Then the turn depends on its query and its second item depends on its own first item.
        assert_eq!(got[0].input["pushDelays"], json!([
            {"step":3,"afterStep":2,"ms":0},
            {"step":6,"afterStep":4,"ms":2500},
        ]));
        assert_eq!(got[0].input["requestBindings"], json!([
            {"step":1,"path":"/args/values/0"},
            {"step":2,"path":"/args/line"},
        ]));
        assert!(interactions(&events)[0].input.get("pushDelays").is_none());
    }

    #[test]
    fn given_an_exchange_and_a_socket_when_turned_into_interactions_then_each_keeps_its_values_and_its_order() {
        // Given
        let events = vec![
            Event::HttpRequest { exchange: 1, method: "GET".into(), target: "/health?x=1".into(), headers: headers(&[("accept", "*/*")]), body: Vec::new() },
            Event::WsOpen { connection: 1, target: "/ws".into(), status: 101 },
            Event::HttpResponse { exchange: 1, status: 200, headers: headers(&[("set-cookie", "a=1"), ("set-cookie", "b=2")]), body: br#"{"ok":true}"#.to_vec() },
            Event::WsFrame { connection: 1, direction: Dir::C2s, opcode: 1, data: br#"{"id":"7","tag":"ping"}"#.to_vec() },
            Event::WsFrame { connection: 1, direction: Dir::S2c, opcode: 2, data: vec![0xff, 0x00] },
            Event::WsClose { connection: 1, direction: None, code: None },
        ];

        // When
        let got = interactions(&events);

        // Then
        assert_eq!(got.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["h0001", "c01"]);
        assert_eq!(got[0].row.as_deref(), Some("http:GET /health"));
        assert_eq!(got[0].steps[1].payload["headers"], json!([["set-cookie", "a=1"], ["set-cookie", "b=2"]]));
        assert_eq!(got[0].steps[1].payload["body"], json!(r#"{"ok":true}"#));
        let channels: Vec<_> = got[1].steps.iter().map(|s| s.channel.clone().unwrap_or_default()).collect();
        assert_eq!(channels, [CHANNEL_OPEN, CHANNEL_WS, CHANNEL_WS, CHANNEL_CLOSE]);
        assert_eq!(got[1].steps[1].rid.as_deref(), Some("7"));
        assert_eq!(got[1].steps[2].kind, StepKind::Binary);
    }

    #[test]
    fn given_a_request_nobody_answered_when_turned_into_an_interaction_then_it_says_so() {
        // Given
        let events = vec![Event::HttpRequest { exchange: 1, method: "POST".into(), target: "/x".into(), headers: Vec::new(), body: vec![0xff] }];

        // When
        let got = interactions(&events);

        // Then
        assert_eq!(got[0].outcome.code.as_deref(), Some("no-answer"));
        assert_eq!(got[0].steps[0].payload["body_b64"], json!("/w=="));
    }
}
