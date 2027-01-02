//! The LeetCode session as stored and the cookie string it is made from.

use serde_json::{json, Map, Value};

/// A session as stored; fields this service does not know survive a rewrite.
#[derive(Debug, Clone, PartialEq)]
pub struct Session(Map<String, Value>);

impl Session {
    pub fn new(session_id: &str, csrf_token: &str, now: u64) -> Self {
        let mut fields = Map::new();
        fields.insert("sessionId".into(), json!(session_id));
        fields.insert("csrfToken".into(), json!(csrf_token));
        fields.insert("capturedAt".into(), json!(now));
        fields.insert("lastVerifiedAt".into(), json!(now));
        fields.insert("status".into(), json!("active"));
        Self(fields)
    }

    /// The stored JSON object, or `None` when the value is not one.
    pub fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Object(fields) => Some(Self(fields)),
            _ => None,
        }
    }

    pub fn to_value(&self) -> Value {
        Value::Object(self.0.clone())
    }

    fn text(&self, field: &str) -> &str {
        self.0.get(field).and_then(Value::as_str).unwrap_or_default()
    }

    pub fn session_id(&self) -> &str {
        self.text("sessionId")
    }

    pub fn csrf_token(&self) -> &str {
        self.text("csrfToken")
    }

    pub fn last_verified_at(&self) -> Option<f64> {
        self.0.get("lastVerifiedAt").and_then(Value::as_f64)
    }

    pub fn expired(mut self) -> Self {
        self.0.insert("status".into(), json!("expired"));
        self
    }

    pub fn verified(mut self, now: u64) -> Self {
        self.0.insert("lastVerifiedAt".into(), json!(now));
        self.0.insert("status".into(), json!("active"));
        self
    }
}

pub struct ParsedCookie {
    pub session_id: Option<String>,
    pub csrf_token: Option<String>,
}

pub fn parse_cookie(raw: &str) -> ParsedCookie {
    let mut session_id = None;
    let mut csrf_token = None;
    for part in raw.split(';').map(str::trim).filter(|part| !part.is_empty()) {
        let Some((name, value)) = part.split_once('=') else { continue };
        match name {
            "LEETCODE_SESSION" => session_id = Some(value.to_string()),
            "csrftoken" => csrf_token = Some(value.to_string()),
            _ => {}
        }
    }
    ParsedCookie { session_id, csrf_token }
}
