use serde_json::{json, Value};
use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 128;
const PENDING_LIMIT: usize = 256;
const FIELD_LIMIT: usize = 256;

pub(crate) struct Activity {
    session: String,
    pending: VecDeque<Request>,
    history: VecDeque<Value>,
}

struct Request {
    id: String,
    method: String,
    path: String,
    at: u64,
}

impl Activity {
    pub(crate) fn new(session: String) -> Self {
        Self { session, pending: VecDeque::new(), history: VecDeque::new() }
    }

    pub(crate) fn sees(method: Option<&str>) -> bool {
        matches!(method, Some("Network.requestWillBeSent" | "Network.responseReceived" | "Network.loadingFailed" | "Page.frameNavigated" | "Page.navigatedWithinDocument" | "Runtime.exceptionThrown"))
    }

    pub(crate) fn event(&mut self, event: &Value) {
        if event["sessionId"].as_str() != Some(self.session.as_str()) {
            return;
        }
        let p = &event["params"];
        let at = now_ms();
        let id = p["requestId"].as_str().unwrap_or_default();
        let row = match event["method"].as_str().unwrap_or_default() {
            "Network.requestWillBeSent" => {
                let previous = self.take_request(id);
                if let (Some(old), Some(status)) = (previous, p["redirectResponse"]["status"].as_u64()) {
                    self.push(old.response(at, status));
                }
                let Some(path) = path(&p["request"]["url"]) else { return };
                if self.pending.len() == PENDING_LIMIT {
                    self.pending.pop_front();
                }
                self.pending.push_back(Request { id: id.into(), method: field(&p["request"]["method"]), path, at });
                return;
            }
            "Network.responseReceived" => {
                let Some((request, status)) = self.take_request(id).zip(p["response"]["status"].as_u64()) else { return };
                request.response(at, status)
            }
            "Network.loadingFailed" => {
                let Some(request) = self.take_request(id) else { return };
                json!({ "kind": "requestFailed", "at": at, "method": request.method, "path": request.path,
                    "reason": field(&p["errorText"]), "durationMs": at.saturating_sub(request.at) })
            }
            "Page.frameNavigated" | "Page.navigatedWithinDocument" => {
                let Some(path) = path(p.get("url").unwrap_or(&p["frame"]["url"])) else { return };
                json!({ "kind": "navigation", "at": at, "path": path })
            }
            "Runtime.exceptionThrown" => {
                let detail = &p["exceptionDetails"];
                json!({ "kind": "exception", "at": at, "path": path(&detail["url"]), "reason": field(&detail["exception"]["className"]) })
            }
            _ => return,
        };
        self.push(row);
    }

    pub(crate) fn input(&mut self, kind: &str, action: u64) {
        self.push(json!({ "kind": kind, "at": now_ms(), "action": action }));
    }

    pub(crate) fn snapshot(&self) -> Vec<Value> {
        self.history.iter().cloned().collect()
    }

    fn take_request(&mut self, id: &str) -> Option<Request> {
        let index = self.pending.iter().position(|r| r.id == id)?;
        self.pending.remove(index)
    }

    fn push(&mut self, row: Value) {
        if self.history.len() == HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(row);
    }
}

impl Request {
    fn response(self, at: u64, status: u64) -> Value {
        json!({ "kind": "response", "at": at, "method": self.method, "path": self.path,
            "status": status, "durationMs": at.saturating_sub(self.at) })
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn field(value: &Value) -> String {
    value.as_str().unwrap_or_default().chars().take(FIELD_LIMIT).collect()
}

fn path(url: &Value) -> Option<String> {
    let (scheme, rest) = url.as_str()?.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let address = rest.split(['?', '#']).next()?;
    let start = address.find('/').unwrap_or(address.len());
    Some(if start == address.len() { "/".into() } else { address[start..].chars().take(FIELD_LIMIT).collect() })
}
