use super::private;
use crate::domain::{Batch, Queue};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server};
use uuid::Uuid;

fn secret() -> String {
    Uuid::new_v4().simple().to_string()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

struct Session {
    control: String,
    code: Option<(String, Instant)>,
    app: Option<String>,
    expires: Instant,
    queue: Queue,
}

#[derive(Default)]
struct Sessions {
    live: HashMap<String, Session>,
    stop: bool,
    owner: String,
}

type Reply = Result<Value, (u16, String)>;
fn bad(message: impl ToString) -> (u16, String) {
    (400, message.to_string())
}
fn unauthorized() -> (u16, String) {
    (401, "invalid or expired device lab credentials".into())
}

impl Sessions {
    fn handle(&mut self, path: &str, bearer: &str, body: Value) -> Reply {
        let at = Instant::now();
        let stamp = now();
        if path == "/v1/sessions" || path == "/v1/shutdown" {
            if bearer != self.owner {
                return Err(unauthorized());
            }
            if path == "/v1/shutdown" {
                self.stop = true;
                return Ok(json!({}));
            }
            let ttl = match body.get("ttlSeconds") {
                None => 3600,
                Some(v) => v
                    .as_u64()
                    .filter(|v| (1..=86400).contains(v))
                    .ok_or_else(|| bad("ttlSeconds must be 1..86400"))?,
            };
            let id = secret();
            let control = secret();
            let result = json!({"session":id,"token":control,"expiresAt":stamp+ttl*1000});
            self.live.insert(
                id,
                Session {
                    control,
                    code: None,
                    app: None,
                    expires: at + Duration::from_secs(ttl),
                    queue: Queue::default(),
                },
            );
            return Ok(result);
        }
        let id = body["session"].as_str().ok_or_else(unauthorized)?;
        let s = self.live.get_mut(id).ok_or_else(unauthorized)?;
        if path == "/v1/pair" {
            if !s
                .code
                .as_ref()
                .is_some_and(|(key, until)| until > &at && key == bearer)
            {
                return Err(unauthorized());
            }
            s.code = None;
            let token = secret();
            let result = json!({"token":token,"session":id});
            s.app = Some(token);
            return Ok(result);
        }
        if matches!(path, "/v1/take" | "/v1/finish") {
            if s.app.as_deref() != Some(bearer) {
                return Err(unauthorized());
            }
        } else if bearer != s.control {
            return Err(unauthorized());
        }
        match path {
            "/v1/code" => {
                let code = secret();
                let result = json!({"code":code,"session":id});
                s.code = Some((code, at + Duration::from_secs(60)));
                Ok(result)
            }
            "/v1/inputs" => {
                let batch: Batch = serde_json::from_value(body["batch"].clone())
                    .map_err(|_| bad("invalid fixture batch"))?;
                s.queue.enqueue(batch, stamp, secret).map_err(bad)
            }
            "/v1/take" => {
                let source = serde_json::from_value(body["source"].clone())
                    .map_err(|_| bad("invalid input source"))?;
                s.queue.take(source, stamp).map_err(|msg| (409, msg))
            }
            "/v1/finish" => s
                .queue
                .finish(
                    body["id"].as_str().unwrap_or(""),
                    body["outcome"].as_str().unwrap_or(""),
                    stamp,
                )
                .map_err(bad),
            "/v1/report" => {
                let mut report = s.queue.report();
                report["paired"] = (s.app.is_some() && s.code.is_none()).into();
                Ok(report)
            }
            "/v1/end" => {
                let report = s.queue.report();
                self.live.remove(id);
                Ok(report)
            }
            _ => Err((404, "unknown fixture operation".into())),
        }
    }

    fn request(&mut self, req: &mut Request) -> Reply {
        if *req.method() != Method::Post {
            return Err((405, "POST required".into()));
        }
        let token = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
            .ok_or_else(unauthorized)?
            .to_owned();
        let limit = 32 * 1024 * 1024;
        let mut bytes = Vec::new();
        req.as_reader()
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(bad)?;
        if bytes.len() as u64 > limit {
            return Err((413, "batch exceeds 32 MiB".into()));
        }
        let body = serde_json::from_slice(&bytes).map_err(|_| bad("expected JSON"))?;
        self.handle(req.url(), &token, body)
    }
}

fn cleanup(dir: &Path, live: &HashMap<String, Session>) -> std::io::Result<()> {
    for file in std::fs::read_dir(dir)? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if !name.ends_with(".control.json") && !name.ends_with(".launch.json") {
            continue;
        }
        let path = file.path();
        if !file.file_type()?.is_file() {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(data) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if data["session"]
            .as_str()
            .is_some_and(|id| !live.contains_key(id))
        {
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
    }
    Ok(())
}

fn local_origin(origin: &str) -> bool {
    let Some(host) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    let valid = |host: &str| matches!(host, "localhost" | "127.0.0.1");
    match host.split_once(':') {
        None => valid(host),
        Some((host, port)) => valid(host) && port.parse::<u16>().is_ok(),
    }
}

pub fn serve(dir: &Path) -> Result<Value, String> {
    let lock = std::fs::File::create(dir.join("service.lock")).map_err(|e| e.to_string())?;
    lock.try_lock()
        .map_err(|_| "fixture service directory is already in use")?;
    let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let url = format!("http://{}", server.server_addr());
    let mut state = Sessions {
        owner: secret(),
        ..Default::default()
    };
    let path = dir.join("service.json");
    cleanup(dir, &state.live).map_err(|e| e.to_string())?;
    private(&path, &json!({"url":url,"token":state.owner}))?;
    println!("{}", json!({"ok":true,"url":url}));
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    while !state.stop {
        let request = server
            .recv_timeout(Duration::from_secs(1))
            .map_err(|e| e.to_string())?;
        let before = state.live.len();
        state.live.retain(|_, s| s.expires > Instant::now());
        if before != state.live.len() {
            cleanup(dir, &state.live).map_err(|e| e.to_string())?;
        }
        let Some(mut req) = request else { continue };
        let origin = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Origin"))
            .map(|h| h.value.to_string());
        let app = matches!(req.url(), "/v1/pair" | "/v1/take" | "/v1/finish");
        let reply = match origin.as_deref() {
            Some(value) if !app || !local_origin(value) => Err((403, "invalid origin".into())),
            Some(_) if *req.method() == Method::Options => Ok(json!({})),
            _ => state.request(&mut req),
        };
        let (status, result) = match reply {
            Ok(mut value) => {
                value["ok"] = true.into();
                (200, value)
            }
            Err((code, error)) => (code, json!({"ok":false,"error":error})),
        };
        if req.url() == "/v1/end" && status == 200 {
            cleanup(dir, &state.live).map_err(|e| e.to_string())?;
        }
        let mut response = Response::from_string(result.to_string())
            .with_status_code(status)
            .with_header(Header::from_bytes("Content-Type", "application/json").unwrap())
            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
        if let Some(origin) = origin.filter(|value| app && local_origin(value)) {
            for (name, value) in [
                ("Access-Control-Allow-Origin", origin.as_str()),
                ("Access-Control-Allow-Methods", "POST"),
                (
                    "Access-Control-Allow-Headers",
                    "Authorization, Content-Type, Traceparent",
                ),
                ("Vary", "Origin"),
            ] {
                response.add_header(Header::from_bytes(name, value).unwrap());
            }
        }
        if let Err(e) = req.respond(response) {
            eprintln!("fixtures: client disconnected: {e}")
        }
    }
    state.live.clear();
    cleanup(dir, &state.live).map_err(|e| e.to_string())?;
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    Ok(json!({"ok":true,"stopped":true}))
}
