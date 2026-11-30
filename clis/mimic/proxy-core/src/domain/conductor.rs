use serde_json::Value;

const CHANNEL_ARG: &str = "__CHANNEL__:";

pub fn kind(value: &Value) -> Option<&str> {
    match value["type"].as_str()? {
        kind @ ("invoke" | "response" | "channel") if value["id"].as_i64().is_some() => Some(kind),
        "event" if value["event"].is_string() => Some("event"),
        _ => None,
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
