use super::{media, private};
use cli_http::Request;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn root() -> Result<PathBuf, String> {
    let dir = PathBuf::from(
        std::env::var_os("WF_FIXTURES_DIR")
            .ok_or("set WF_FIXTURES_DIR to a private fixture directory")?,
    );
    if !dir.is_dir() {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .map_err(|e| e.to_string())?;
    }
    dir.canonicalize().map_err(|e| e.to_string())
}

fn config(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
        .map_err(|_| "invalid session file".into())
}

pub fn request(auth: &Value, op: &str, mut body: Value) -> Result<Value, String> {
    let url = auth["url"].as_str().ok_or("missing service URL")?;
    let token = auth["token"].as_str().ok_or("missing session credential")?;
    body["session"] = auth["session"].clone();
    let result = Request::post(&format!("{url}/v1/{op}"))
        .direct()
        .timeout(Duration::from_secs(8))
        .header("Authorization", &format!("Bearer {token}"))
        .json(&body)
        .send()?;
    let v: Value = serde_json::from_slice(&result.body)
        .map_err(|_| "invalid response from fixture service")?;
    if v["ok"] != true || !result.ok() {
        return Err(v["error"]
            .as_str()
            .unwrap_or("fixture request failed")
            .into());
    }
    Ok(v)
}

pub fn owner(op: &str, body: Value) -> Result<Value, String> {
    let service = config(&root()?.join("service.json"))?;
    let mut response = request(&service, op, body)?;
    response["url"] = service["url"].clone();
    Ok(response)
}

pub fn path(kind: &str) -> Result<PathBuf, String> {
    let name = std::env::var("WF_FIXTURES_SESSION").unwrap_or_else(|_| "default".into());
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err("invalid session name".into());
    }
    Ok(root()?.join(format!("{name}.{kind}.json")))
}

pub fn create(ttl: u64) -> Result<Value, String> {
    let path = path("control")?;
    if path.exists() {
        return Err("session exists, end it or select another WF_FIXTURES_SESSION".into());
    }
    let credentials = owner("sessions", json!({"ttlSeconds":ttl}))?;
    let mut file = tempfile::NamedTempFile::new_in(root()?).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, &credentials).map_err(|e| e.to_string())?;
    if let Err(e) = file.persist_noclobber(&path) {
        request(&credentials, "end", json!({}))?;
        return Err(e.to_string());
    }
    Ok(json!({"ok":true,"session":credentials["session"],"expiresAt":credentials["expiresAt"]}))
}

pub fn control(op: &str, body: Value) -> Result<Value, String> {
    request(&config(&path("control")?)?, op, body)
}

pub fn launch() -> Result<Value, String> {
    let auth = config(&path("control")?)?;
    let mut launch = request(&auth, "code", json!({}))?;
    launch["url"] = auth["url"].clone();
    let dest = path("launch")?;
    private(&dest, &launch)?;
    Ok(json!({"ok":true,"launchFile":dest}))
}

pub fn launch_url(base: &str) -> Result<String, String> {
    if base.contains("wfInput") || base.contains('#') {
        return Err("use a clean launch URL".into());
    }
    let auth = config(&path("control")?)?;
    let launch = request(&auth, "code", json!({}))?;
    let port = auth["url"]
        .as_str()
        .and_then(|u| u.strip_prefix("http://127.0.0.1:"))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or("expected loopback fixtures")?;
    let session = launch["session"].as_str().ok_or("missing session")?;
    let code = launch["code"].as_str().ok_or("missing launch code")?;
    let separator = if base.contains('?') { '&' } else { '?' };
    Ok(format!("{base}{separator}wfInput={port}.{session}.{code}"))
}

pub fn wait_paired(ms: u64) -> Result<bool, String> {
    let auth = config(&path("control")?)?;
    waits::wait_until(
        "device lab pairing",
        Duration::from_millis(ms),
        || match request(&auth, "report", json!({})) {
            Ok(report) if report["paired"] == true => Some(Ok(true)),
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        },
    )
    .map_err(|_| {
        "device lab did not pair before capture. Check the test build and launch with a fresh code."
    })?
}

pub fn prepare(item: &Value) -> Result<Value, String> {
    let mut input = if let Some(file) = item.as_str() {
        json!({"path":file})
    } else {
        item.clone()
    };
    let object = input.as_object_mut().ok_or("expected a file or input")?;
    if let Some(paths) = object
        .remove("paths")
        .or_else(|| object.remove("path").map(|v| json!([v])))
    {
        let files = paths
            .as_array()
            .ok_or("expected ordered file paths")?
            .iter()
            .map(|p| media::file(Path::new(p.as_str().ok_or("expected file path")?)))
            .collect::<Result<Vec<_>, String>>()?;
        object.insert("files".into(), json!(files));
    }
    Ok(input)
}

pub fn upload(source: &str, items: &[Value], replace: bool) -> Result<Value, String> {
    let inputs = items.iter().map(prepare).collect::<Result<Vec<_>, _>>()?;
    control(
        "inputs",
        json!({"batch":{"source":source,"items":inputs,"replace":replace}}),
    )
}

pub fn report() -> Result<Value, String> {
    control("report", json!({}))
}

pub fn wait(id: &str, event: &str, ms: u64) -> Result<Value, String> {
    if !matches!(event, "consumed" | "finished" | "cancelled" | "failed") {
        return Err("unknown fixture event".into());
    }
    let mut last = "not queued".to_owned();
    let auth = config(&path("control")?)?;
    let result = waits::wait_until("fixture event", Duration::from_millis(ms), || {
        let report = match request(&auth, "report", json!({})) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        if let Some(row) = report["history"].as_array()?.iter().find(|r| r["id"] == id) {
            last = row["outcome"].as_str()?.to_owned();
            if event == last || (event == "consumed" && row["consumedAt"].is_number()) {
                return Some(Ok(row.clone()));
            }
            if row["endedAt"].is_number() {
                return Some(Err(format!("fixture {id}: expected {event}, got {last}")));
            }
        } else if report["pending"].as_array()?.iter().any(|r| r["id"] == id) {
            last = "pending".into();
        }
        None
    });
    result
        .map_err(|_| format!("timeout waiting for {event} on fixture {id}, last state: {last}"))?
}

pub fn end() -> Result<Value, String> {
    control("end", json!({}))
}
