//! Request parsing, routing and responses.
use crate::infrastructure::socket;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use t3_contracts::environment::ORCHESTRATION_PROTOCOL_HEADER;
use t3_contracts::wire;
use t3_core::usecases::attachments::{ASSET_PREFIX, MAX_UPLOAD_BYTES, UPLOAD_PREFIX};
use t3_core::usecases::history::EnvironmentRequest;
use t3_core::usecases::voice::MAX_BODY_BYTES as MAX_VOICE_BYTES;
use t3_core::{Refusal, Service};

const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 64 * 1024;
/// The upload route takes the attachment's bytes: as much as the agent API keeps, with longer to read them in.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);
/// `/api/hooks/:a/:b`, the webhook routes: no webhook is built here, so each is a hook that does not exist.
const HOOKS: &str = "/api/hooks/";
/// `GET /api/orchestration/threads/:threadId/history` and `.../transcript`.
const THREADS: &str = "/api/orchestration/threads/";
const VOICE_TRANSCRIBE: &str = "/api/voice/transcribe";

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// A transcribe request longer than the route reads: its body was left unread.
    pub oversized: bool,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if bytes.get(i + 1..i + 3).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) => {
                out.push(u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("00"), 16).unwrap_or(0));
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn pairs(text: &str) -> Vec<(String, String)> {
    text.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').map_or((percent_decode(p), String::new()), |(k, v)| (percent_decode(k), percent_decode(v)))).collect()
}

fn read_request(stream: &mut TcpStream) -> Result<Request, &'static str> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return Err("request head too large");
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return Err("connection closed"),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("/"));
    let (path, query) = target.split_once('?').map_or((target, ""), |(p, q)| (p, q));
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let length: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let upload = method == "POST" && (path.starts_with(&format!("{UPLOAD_PREFIX}/")) || path == "/api/mobile/terminal-images");
    let voice = method == "POST" && path == VOICE_TRANSCRIBE;
    if length > if upload { MAX_UPLOAD_BYTES as usize } else if voice { MAX_VOICE_BYTES } else if path == "/api/mobile/notes" { 4 * 1024 * 1024 } else { MAX_BODY } {
        if voice {
            return Ok(Request { method, path: path.to_string(), query: pairs(query), headers, body: Vec::new(), oversized: true });
        }
        return Err("request body too large");
    }
    if upload || voice {
        let _ = stream.set_read_timeout(Some(UPLOAD_TIMEOUT));
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return Err("connection closed"),
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    body.truncate(length);
    Ok(Request { method, path: path.to_string(), query: pairs(query), headers, body, oversized: false })
}

const CORS_PREFLIGHT: &str = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: authorization, content-type, b3, traceparent, x-t3-orchestration-protocol\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n";
/// The headers the recorded server sends on every answer.
const COMMON: &str = "Access-Control-Allow-Origin: *\r\nVary: Accept-Encoding\r\n";
const NO_STORE: &str = "Cache-Control: no-store\r\nPragma: no-cache\r\n";

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        409 => "Conflict",
        400 => "Bad Request",
        415 => "Unsupported Media Type",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        422 => "Unprocessable Content",
        426 => "Upgrade Required",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

pub fn respond(stream: &mut TcpStream, status: u16, body: &Value) {
    respond_with(stream, status, body, "")
}

/// A plain text answer, as the pin's attachment and asset routes give.
fn respond_text(stream: &mut TcpStream, status: u16, text: &str) {
    record_status(status);
    let head = format!("HTTP/1.1 {status} {}\r\n{COMMON}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reason(status), text.len());
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(text.as_bytes())).and_then(|()| stream.flush());
}

/// What the pin answers a request its schema refuses: the status and the CORS header, nothing else.
fn respond_bare(stream: &mut TcpStream, status: u16) {
    record_status(status);
    let head = format!("HTTP/1.1 {status} {}\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", reason(status));
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.flush());
}

/// A JSON route given a body that does not say it is JSON.
fn respond_unsupported(stream: &mut TcpStream) {
    record_status(415);
    const TEXT: &str = "Unsupported content-type: text/plain";
    let head = format!("HTTP/1.1 415 {}\r\n{COMMON}Content-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reason(415), TEXT.len());
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(TEXT.as_bytes())).and_then(|()| stream.flush());
}

fn is_octet_stream(request: &Request) -> bool {
    request.header("content-type").is_some_and(|t| t.to_ascii_lowercase().contains("application/octet-stream"))
}

fn is_json(request: &Request) -> bool {
    request.header("content-type").is_some_and(|t| t.to_ascii_lowercase().contains("json"))
}

/// The JSON object a POST route takes, or the answer already sent: 415 for a body that is not declared JSON, a bare 400 for one that is not an object.
fn json_object(stream: &mut TcpStream, request: &Request) -> Option<Value> {
    if !is_json(request) {
        respond_unsupported(stream);
        return None;
    }
    let body = serde_json::from_slice::<Value>(&request.body).ok().filter(Value::is_object);
    if body.is_none() {
        respond_bare(stream, 400);
    }
    body
}

fn respond_empty(stream: &mut TcpStream, status: u16) {
    record_status(status);
    let head = format!("HTTP/1.1 {status} {}\r\n{COMMON}Content-Length: 0\r\nConnection: close\r\n\r\n", reason(status));
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.flush());
}

/// `GET /api/assets/<token>/<name>`: the headers from what the attachment is, then its bytes chunk by chunk as the agent API gives them.
fn send_asset(stream: &mut TcpStream, svc: &Service, token: &str) {
    let asset = match svc.asset_open(token) {
        Ok(asset) => asset,
        Err(failure) => return respond_text(stream, failure.status, &failure.text),
    };
    let name: String = asset.name.chars().map(|c| if (c.is_ascii_graphic() && !matches!(c, '"' | '\\' | '/')) || c == ' ' { c } else { '_' }).collect();
    record_status(200);
    let disposition = if asset.inline { "inline" } else { "attachment" };
    let head = format!(
        "HTTP/1.1 200 OK\r\n{COMMON}Content-Type: {}\r\nContent-Length: {}\r\nCache-Control: private, max-age=3600\r\nX-Content-Type-Options: nosniff\r\nContent-Disposition: {disposition}; filename=\"{name}\"\r\nConnection: close\r\n\r\n",
        asset.mime_type.replace(['\r', '\n'], ""),
        asset.size
    );
    if stream.write_all(head.as_bytes()).is_err() || stream.write_all(&asset.first).is_err() {
        return;
    }
    let (mut offset, mut done) = (asset.first.len() as u64, asset.eof);
    while !done {
        // A failure part way ends the connection short of its Content-Length, which a client reads as a failed download
        let Ok((bytes, eof)) = svc.asset_read(&asset.id, offset) else { return };
        if bytes.is_empty() || stream.write_all(&bytes).is_err() {
            return;
        }
        offset += bytes.len() as u64;
        done = eof;
    }
    let _ = stream.flush();
}

fn respond_with(stream: &mut TcpStream, status: u16, body: &Value, extra: &str) {
    let text = if status == 204 { String::new() } else { body.to_string() };
    respond_json_bytes(stream, status, text.as_bytes(), extra);
}

fn respond_json_bytes(stream: &mut TcpStream, status: u16, bytes: &[u8], extra: &str) {
    record_status(status);
    let cors = if status == 204 { CORS_PREFLIGHT } else { COMMON };
    let head = format!("HTTP/1.1 {status} {}\r\n{cors}{extra}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reason(status), bytes.len());
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(bytes)).and_then(|()| stream.flush());
}

fn source_control_response(stream: &mut TcpStream, request: &Request, body: Value) {
    let json = body.to_string();
    let extra = format!("{NO_STORE}Vary: Accept-Encoding\r\n");
    let gzip = request.header("accept-encoding").is_some_and(|list| list.split(',').any(|coding| coding.trim().eq_ignore_ascii_case("gzip")));
    if gzip && json.len() >= 4096 {
        let mut compressed = Vec::new();
        let mut encoder = flate2::read::GzEncoder::new(json.as_bytes(), flate2::Compression::fast());
        if encoder.read_to_end(&mut compressed).is_ok() && compressed.len() < json.len() {
            return respond_json_bytes(stream, 200, &compressed, &format!("{extra}Content-Encoding: gzip\r\n"));
        }
    }
    respond_json_bytes(stream, 200, json.as_bytes(), &extra);
}

fn refused(stream: &mut TcpStream, r: Refusal, extra: &str) {
    if r.body.is_null() {
        return respond_bare(stream, r.status);
    }
    respond_with(stream, r.status, &r.body, extra);
}

fn voice_answer(stream: &mut TcpStream, answer: Result<Value, Refusal>) {
    match answer {
        Ok(body) => respond(stream, 200, &body),
        Err(r) => refused(stream, r, ""),
    }
}

fn guest_error(stream: &mut TcpStream, r: t3_core::usecases::guest::GuestRefusal) {
    respond_with(stream, r.status, &json!({"reason": r.reason, "message": r.message}), NO_STORE);
}

/// The value of one cookie of the request.
fn cookie<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request.header("cookie")?.split(';').filter_map(|c| c.trim().split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v)
}

/// `204` with the guest's session cookie: one per share, readable by no script, sent only to the guest routes.
fn respond_joined(stream: &mut TcpStream, share: &str, token: &str) {
    record_status(204);
    let head = format!("HTTP/1.1 204 No Content\r\n{COMMON}{NO_STORE}Set-Cookie: t3_guest_{share}={token}; HttpOnly; Secure; SameSite=Strict; Path=/api/guest; Max-Age={}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", t3_core::usecases::guest::TTL_MS / 1000);
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.flush());
}

fn record_status(status: u16) {
    tracing::Span::current().record("http.response.status_code", status);
}

fn route_name(path: &str) -> &str {
    match path {
        "/.well-known/oauth-authorization-server" | "/.well-known/oauth-protected-resource" | "/.well-known/oauth-protected-resource/mcp" |
        "/.well-known/t3/environment" | "/api/auth/browser-session" | "/api/auth/clients/revoke" |
        "/api/auth/clients/revoke-others" | "/api/auth/pairing-links/revoke" | "/api/auth/pairing-token" |
        "/api/auth/session" | "/api/auth/websocket-ticket" | "/api/connect/link-proof" |
        "/api/connect/link-state" | "/api/connect/preferences" | "/api/connect/reachability" |
        "/api/connect/relay-config" | "/api/connect/unlink" | "/api/guest/messages" |
        "/api/mobile/workspace-tabs" | "/api/mobile/notes" | "/api/guest/redeem" | "/api/mobile/home" | "/api/mobile/workspace-disclosure" | "/api/mobile/workspace-statuses" | "/api/mobile/agents" | "/api/mobile/workspaces" | "/api/mobile/source-control/checkout" | "/api/mobile/source-control/history" | "/api/mobile/source-control/commit" | "/api/mobile/source-control/changes" | "/api/mobile/source-control/file" | "/api/mobile/source-control/branches" | "/api/mobile/source-control/pull-request" | "/api/mobile/workspace-preferences" | "/api/orchestration/shell" | "/api/projects" |
        "/api/projects/mutate" | "/api/pull-requests/diff" | "/api/t3-connect/health" |
        "/api/t3-connect/mint-credential" | "/api/voice/acceleration" | "/api/voice/cloud/keys" |
        "/api/voice/cloud/openrouter/models" | "/api/voice/model-unload-timeout" | "/api/voice/models" |
        "/api/voice/models/cancel" | "/api/voice/models/download" | "/api/voice/models/link" |
        "/api/voice/models/prepare" | "/api/voice/models/remove" | "/api/voice/models/select" |
        "/api/voice/post-process" | "/api/voice/status" | "/api/voice/transcribe" |
        "/health" | "/oauth/mcp/approval" | "/oauth/mcp/authorize" |
        "/oauth/mcp/decision" | "/oauth/mcp/register" | "/oauth/mcp/token" |
        "/oauth/token" | "/ws" | "/api/preview-stream/ws" => path,
        _ if path.starts_with("/api/auth/websocket-ticket/") => "/api/auth/websocket-ticket/:use",
        _ if path.starts_with(THREADS) => match path[THREADS.len()..].split_once('/') {
            None => "/api/orchestration/threads/:threadId",
            Some((_, "history")) => "/api/orchestration/threads/:threadId/history",
            Some((_, "transcript")) => "/api/orchestration/threads/:threadId/transcript",
            Some((_, "session-context")) => "/api/orchestration/threads/:threadId/session-context",
            Some((_, "bounded")) => "/api/orchestration/threads/:threadId/bounded",
            _ => "unknown",
        },
        _ if path.starts_with("/api/voice/cloud/") && path.ends_with("/key") => "/api/voice/cloud/:provider/key",
        _ if path.starts_with("/api/voice/cloud/") && path.ends_with("/transcribe") => "/api/voice/cloud/:provider/transcribe",
        _ if path.starts_with(HOOKS) => "/api/hooks/:hookId/:token",
        _ if path.starts_with(UPLOAD_PREFIX) => "attachment.upload",
        _ if path.starts_with(ASSET_PREFIX) => "asset",
        _ => "unknown",
    }
}

pub fn handle(mut stream: TcpStream, svc: &Service, stop: &AtomicBool) {
    // Accepted sockets can inherit the listener's nonblocking mode on macOS.
    if stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let request = match read_request(&mut stream) {
        Ok(r) => r,
        Err(m) => return tracing::info_span!("t3.http.invalid", http.response.status_code = 400).in_scope(|| respond(&mut stream, 400, &wire::bad_request(m))),
    };
    let method = match request.method.as_str() { m @ ("GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS") => m, _ => "OTHER" };
    let span = tracing::info_span!("t3.http", otel.name = %format!("t3.http.{method} {}", route_name(&request.path)), http.response.status_code = tracing::field::Empty).entered();
    let auth = request.header("authorization");
    match (request.method.as_str(), request.path.as_str()) {
        ("OPTIONS", _) => respond(&mut stream, 204, &Value::Null),
        ("GET", "/health") => respond(&mut stream, 200, &json!({"ok": true, "service": "t3-serve", "version": env!("CARGO_PKG_VERSION"), "commit": std::env::var("GIT_COMMIT").ok().filter(|c| !c.is_empty()).unwrap_or_else(|| "unknown".into())})),
        ("GET", "/.well-known/t3/environment") => respond(&mut stream, 200, &svc.descriptor()),
        ("GET", "/api/auth/session") => respond(&mut stream, 200, &svc.session(auth)),
        ("POST", "/oauth/token") => {
            let form = if request.header("content-type").is_some_and(|t| t.contains("json")) {
                serde_json::from_slice::<Value>(&request.body).ok().and_then(|v| v.as_object().cloned()).map(|o| o.into_iter().filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string()))).collect()).unwrap_or_default()
            } else {
                pairs(&String::from_utf8_lossy(&request.body))
            };
            match svc.exchange(&form) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", path) if path == "/api/auth/websocket-ticket" || path.starts_with("/api/auth/websocket-ticket/") => {
            let use_ = path.strip_prefix("/api/auth/websocket-ticket/").unwrap_or("rpc");
            match svc.ticket(auth, use_) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", "/api/auth/pairing-token") => {
            if !is_json(&request) {
                return respond_unsupported(&mut stream);
            }
            let body = if request.body.is_empty() { Some(json!({})) } else { serde_json::from_slice::<Value>(&request.body).ok().filter(Value::is_object) };
            let Some(body) = body else { return respond_bare(&mut stream, 400) };
            match svc.pairing_credential(auth, &body) {
                Ok(answer) => respond_with(&mut stream, 200, &answer, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", path @ ("/api/auth/browser-session" | "/api/auth/clients/revoke" | "/api/auth/pairing-links/revoke")) => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            let answer = match path {
                "/api/auth/browser-session" => svc.browser_session(&body),
                "/api/auth/clients/revoke" => svc.revoke_client(auth, &body),
                _ => svc.revoke_pairing_link(auth, &body),
            };
            match answer {
                Ok(body) => respond(&mut stream, 200, &body),
                Err(r) => refused(&mut stream, r, ""),
            }
        }
        ("POST", "/api/auth/clients/revoke-others") => match svc.revoke_other_clients(auth) {
            Ok(body) => respond(&mut stream, 200, &body),
            Err(r) => refused(&mut stream, r, ""),
        },
        ("GET" | "POST" | "PUT" | "PATCH", path) if path.strip_prefix(HOOKS).and_then(|rest| rest.split_once('/')).is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('/')) => {
            respond_with(&mut stream, 404, &json!({"error": "hook_not_found"}), "x-t3-hook-outcome: not_found\r\n")
        }
        ("GET", "/api/mobile/source-control/checkout") => {
            let param = |name: &str| request.query.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
            let Some(thread) = param("thread").filter(|id| !id.is_empty()) else { return respond(&mut stream, 400, &json!({})); };
            match svc.thread_checkout_http(auth, thread, param("checkout")) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET" | "POST", "/api/mobile/workspace-tabs") => {
            let checkout = request.query.iter().find(|(k, _)| k == "checkout").map(|(_,v)| v.as_str()).unwrap_or("");
            let mutation = if request.method == "POST" {
                let Some(body) = json_object(&mut stream, &request) else { return };
                Some(body)
            } else { None };
            match svc.workspace_tabs_http(auth, checkout, mutation) {
                Ok(layout) => respond_with(&mut stream, 200, &layout, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", "/api/mobile/terminal-images") => {
            let checkout = request.query.iter().find(|(k,_)| k=="checkout").map(|(_,v)|v.as_str()).unwrap_or("");
            match svc.terminal_image(auth, checkout, &request.body) {
                Ok(image) => respond_with(&mut stream, 200, &image, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET", "/api/mobile/notes") => {
            let query = |key: &str| request.query.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or("");
            let action = t3_core::ports::NoteAction::Read { path: query("path").into() };
            match svc.checkout_note_http(auth, query("checkout"), action) {
                Ok(doc) => respond_with(&mut stream, 200, &doc, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        (method @ ("POST" | "PUT"), "/api/mobile/notes") => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            let action = if method == "POST" {
                t3_core::ports::NoteAction::Create
            } else if let (Some(path), Some(previous), Some(content)) = (body["path"].as_str(), body["previous"].as_str(), body["content"].as_str()) {
                t3_core::ports::NoteAction::Save { path: path.into(), previous: previous.into(), content: content.into() }
            } else {
                return refused(&mut stream, Refusal::bare(422), NO_STORE);
            };
            match svc.checkout_note_http(auth, body["checkout"].as_str().unwrap_or(""), action) {
                Ok(doc) => respond_with(&mut stream, 200, &doc, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET", "/api/mobile/agents") => match svc.mobile_agents_http(auth) {
            Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
            Err(r) => refused(&mut stream, r, NO_STORE),
        },
        ("GET", "/api/mobile/home") => match svc.mobile_home_http(auth) {
            Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
            Err(r) => refused(&mut stream, r, NO_STORE),
        },
        ("GET", path @ ("/api/mobile/source-control/history" | "/api/mobile/source-control/commit" | "/api/mobile/source-control/changes" | "/api/mobile/source-control/file" | "/api/mobile/source-control/branches" | "/api/mobile/source-control/pull-request")) => {
            let param = |key: &str| request.query.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
            let result = if path.ends_with("/pull-request") {
                svc.checkout_pull_request_http(auth, param("checkout"))
            } else if path.ends_with("/branches") {
                svc.checkout_branches_http(auth, param("checkout"))
            } else if path.ends_with("/file") {
                svc.checkout_file_http(auth, param("checkout"), param("head"), param("base"), param("path"), param("oldPath"))
            } else if path.ends_with("/commit") {
                svc.checkout_commit_http(auth, param("checkout"), param("sha"))
            } else if path.ends_with("/changes") {
                svc.checkout_changes_http(auth, param("checkout"))
            } else {
                svc.checkout_history_http(auth, param("checkout"), param("head"), param("base"), param("offset"))
            };
            match result {
                Ok(body) => source_control_response(&mut stream, &request, body),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", "/api/mobile/source-control/pull-request") => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            match svc.link_checkout_pull_request_http(auth, body) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", "/api/mobile/source-control/branches") => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            match svc.switch_checkout_branch_http(auth, body) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET", "/api/mobile/workspace-statuses") => {
            match svc.workspace_statuses_http(auth) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("POST", "/api/mobile/workspaces") => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            match svc.edit_mobile_workspace(auth, body) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET", "/api/mobile/workspaces") => {
            let checkout = request.query.iter().find(|(k, _)| k == "checkout").map(|(_, v)| v.as_str());
            match svc.mobile_workspaces_http(auth, checkout) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET" | "POST", "/api/mobile/workspace-disclosure") => {
            let change = if request.method == "POST" {
                let Some(body) = json_object(&mut stream, &request) else { return };
                Some(body)
            } else { None };
            match svc.workspace_disclosure_http(auth, change.as_ref()) {
                Ok(body) => respond_with(&mut stream, 200, &body, NO_STORE),
                Err(r) => refused(&mut stream, r, NO_STORE),
            }
        }
        ("GET" | "POST", "/api/mobile/workspace-preferences") => {
            let patch = if request.method == "POST" {
                let Some(body) = json_object(&mut stream, &request) else { return };
                Some(body)
            } else { None };
            match svc.workspace_preferences_http(auth, patch.as_ref()) {
                Ok(body) => respond(&mut stream, 200, &body),
                Err(r) => refused(&mut stream, r, ""),
            }
        }
        ("GET", "/api/projects") => match svc.projects_snapshot_http(auth) {
            Ok(body) => respond(&mut stream, 200, &body),
            Err(r) => refused(&mut stream, r, ""),
        },
        ("GET", "/api/preview-stream/ws") => match svc.preview_viewer(&request.query) {
            Ok(viewer) => socket::preview(stream, &request, viewer, stop, span),
            Err(r) => refused(&mut stream, r, NO_STORE),
        },
        ("GET", "/ws") => match svc.connect(&request.query) {
            Ok(connection) => socket::upgrade(stream, &request, connection, stop, span),
            Err(r) => refused(&mut stream, r, ""),
        },
        ("GET", "/api/orchestration/shell") => {
            let env = EnvironmentRequest { authorization: auth, protocol: request.header(ORCHESTRATION_PROTOCOL_HEADER) };
            match svc.shell_snapshot_http(&env) {
                Ok(body) => respond(&mut stream, 200, &body),
                Err(r) => refused(&mut stream, r, ""),
            }
        }
        ("POST", "/api/pull-requests/diff") => {
            if !is_json(&request) {
                return respond_unsupported(&mut stream);
            }
            let env = EnvironmentRequest { authorization: auth, protocol: request.header(ORCHESTRATION_PROTOCOL_HEADER) };
            match svc.pull_request_diff_http(&env, &request.body) {
                Ok(body) => respond(&mut stream, 200, &body),
                Err(r) => refused(&mut stream, r, ""),
            }
        }
        ("GET", path) if path.starts_with(THREADS) => {
            let env = EnvironmentRequest { authorization: auth, protocol: request.header(ORCHESTRATION_PROTOCOL_HEADER) };
            let answer = match path[THREADS.len()..].split_once('/') {
                Some((thread, "history")) => svc.thread_history_page(&env, &percent_decode(thread), &request.query),
                Some((thread, "transcript")) => svc.thread_transcript(&env, &percent_decode(thread)),
                Some((thread, "session-context")) => svc.session_context_http(&env, &percent_decode(thread), request.query.iter().any(|(key, value)| key == "savedTabs" && value == "1")),
                Some((thread, "bounded")) => svc.thread_bounded_snapshot(&env, &percent_decode(thread), request.query.iter().any(|(key, value)| key == "rcaChatLayout" && value == "1")),
                _ => return respond(&mut stream, 404, &json!({"code": "not_found", "message": "No such route."})),
            };
            match answer {
                Ok(body) => respond(&mut stream, 200, &body),
                Err(r) => refused(&mut stream, r, ""),
            }
        }
        ("POST", "/api/guest/redeem") => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            match svc.guest_redeem(&body) {
                Ok((token, share)) => respond_joined(&mut stream, &share, &token),
                Err(r) => guest_error(&mut stream, r),
            }
        }
        ("POST", "/api/guest/messages") => {
            let Some(body) = json_object(&mut stream, &request) else { return };
            let share = request.query.iter().find(|(k, _)| k == "share").map_or("", |(_, v)| v.as_str());
            let session = cookie(&request, &format!("t3_guest_{share}")).unwrap_or("");
            match svc.guest_submit(session, share, &body) {
                Ok(()) => respond_with(&mut stream, 204, &Value::Null, NO_STORE),
                Err(r) => guest_error(&mut stream, r),
            }
        }
        ("GET", "/api/voice/status") => voice_answer(&mut stream, svc.voice_status(auth)),
        ("GET", "/api/voice/models") => voice_answer(&mut stream, svc.voice_models(auth, &request.query)),
        ("POST", path @ ("/api/voice/models/select" | "/api/voice/models/download" | "/api/voice/models/cancel")) => {
            if !is_json(&request) {
                return respond_unsupported(&mut stream);
            }
            let answer = match path {
                "/api/voice/models/select" => svc.voice_select_model(auth, &request.body),
                "/api/voice/models/download" => svc.voice_download_model(auth, &request.body),
                _ => svc.voice_cancel_model_download(auth, &request.body),
            };
            voice_answer(&mut stream, answer)
        }
        ("POST", VOICE_TRANSCRIBE) => {
            if !is_octet_stream(&request) {
                return respond_unsupported(&mut stream);
            }
            if request.oversized {
                return refused(&mut stream, svc.voice_body_too_large(auth), "");
            }
            voice_answer(&mut stream, svc.voice_transcribe(auth, &request.body))
        }
        ("POST", path) if path.starts_with(&format!("{UPLOAD_PREFIX}/")) => {
            let length = request.header("content-length").and_then(|v| v.parse::<u64>().ok());
            match svc.attachment_upload(&path[UPLOAD_PREFIX.len() + 1..], &request.body, length) {
                Ok(()) => respond_empty(&mut stream, 204),
                Err(failure) => respond_text(&mut stream, failure.status, &failure.text),
            }
        }
        ("GET", path) if path.starts_with(&format!("{ASSET_PREFIX}/")) => match path[ASSET_PREFIX.len() + 1..].split_once('/') {
            Some((token, _name)) if !token.is_empty() => send_asset(&mut stream, svc, token),
            _ => respond_text(&mut stream, 404, "Not Found"),
        },
        _ => respond(&mut stream, 404, &json!({"code": "not_found", "message": "No such route."})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_percent_escapes_and_plus_signs_when_decoded_then_plus_is_a_space_and_broken_escapes_stay_as_written() {
        assert_eq!(percent_decode("a+b%20c%C3%A9"), "a b c\u{e9}");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    #[test]
    fn given_a_query_string_when_split_into_pairs_then_empty_parts_are_skipped_and_a_key_without_a_value_has_an_empty_one() {
        assert_eq!(pairs("a=1&&b=x%20y&flag"), [("a".into(), "1".into()), ("b".into(), "x y".into()), ("flag".into(), String::new())]);
        assert!(pairs("").is_empty());
    }
}
