//! Durable desktop input to the authenticated problem stream. Each entry binds to an answer before upload.
use agent_api_client::{Client, Config};
use agent_api_proto::{GroupName, Method};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wf_kit::args::{parse_spec, Positional, Spec};

const GROUP: GroupName = GroupName::new("agent.problems");
const SUBMIT: Method = Method::new(GROUP, "problem.capture");
const DESTINATION: Method = Method::new(GROUP, "problem.destination");

fn persist(path: &Path, state: &Value) -> Result<(), String> {
    let next = path.with_extension("tmp");
    let mut out = OpenOptions::new()
        .mode(0o600)
        .truncate(true)
        .write(true)
        .create(true)
        .open(&next)
        .map_err(|e| e.to_string())?;
    out.write_all(state.to_string().as_bytes())
        .and_then(|_| out.sync_all())
        .and_then(|_| fs::rename(next, path))
        .map_err(|e| e.to_string())
}

fn screenshot(path: &str) -> Result<String, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > 9_000_000 {
        return Err("Screenshot exceeds 9 MB".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[255, 216, 255]) {
        "jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return Err("Expected PNG, JPEG or WebP".into());
    };
    Ok(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}

fn deliver(
    config: &Config,
    path: &Path,
    file: Option<&str>,
    new: bool,
    target: Option<&str>,
) -> Result<Value, String> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .mode(0o600)
        .write(true)
        .open(path.with_extension("lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let mut state: Value = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            json!({"origin":config.url,"queue":[],"sequence":0,"selected":null})
        }
        Err(e) => return Err(e.to_string()),
    };
    if state["origin"] != config.url {
        return Err("Use a separate capture directory for each RCA endpoint".into());
    }
    let captured = file
        .map(|file| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?;
            screenshot(file).map(|image| (now, image))
        })
        .transpose()?;
    let mut client = Client::connect(config.clone()).ok();
    let mut queue = state["queue"]
        .as_array()
        .cloned()
        .ok_or("Invalid capture queue")?;
    if queue.is_empty() {
        if let Some(session) = client.as_mut() {
            match session.call(DESTINATION, json!({})) {
                Ok(status) => state["selected"] = status["selected"].clone(),
                Err(error)
                    if matches!(error.code.as_str(), "TIMEOUT" | "DISCONNECTED" | "CONNECT") =>
                {
                    client = None
                }
                Err(error) => return Err(error.to_string()),
            }
        }
    }
    let mut accepted = Value::Null;
    if let Some((now, image)) = captured {
        let seq = state["sequence"].as_u64().unwrap_or_default() + 1;
        let id = format!("desktop-{}-{seq}", now.as_nanos());
        let parent = if new {
            None
        } else {
            target.or_else(|| state["selected"].as_str())
        };
        let mode = if parent.is_some() { "revise" } else { "new" };
        queue.push(json!({"id":id,"mode":mode,"parent":parent,"sources":[{"kind":"image","id":id,"at":now.as_millis() as u64,"text":format!("Screenshot {seq}"),"image":image}]}));
        state["sequence"] = json!(seq);
        state["queue"] = json!(queue);
        if target.is_none() {
            state["selected"] = json!(id);
        }
        persist(path, &state)?;
    }
    if let Some(session) = client.as_mut() {
        while let Some(item) = queue.first() {
            match session.call(SUBMIT, item.clone()) {
                Ok(receipt) => {
                    if state["selected"] == item["id"] {
                        state["selected"] = receipt["id"].clone();
                    }
                    let submitted = queue.remove(0);
                    if receipt["id"] != submitted["id"] {
                        for pending in &mut queue {
                            if pending["parent"] == submitted["id"] {
                                pending["parent"] = receipt["id"].clone();
                            }
                        }
                    }
                    accepted = receipt;
                    state["queue"] = json!(queue);
                    persist(path, &state)?;
                }
                Err(e) if matches!(e.code.as_str(), "TIMEOUT" | "DISCONNECTED" | "CONNECT") => {
                    break
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        persist(path, &state)?;
    }
    Ok(
        json!({"ok":true,"online":client.is_some(),"queued":queue.len(),"receipt":accepted,"selected":state["selected"]}),
    )
}

fn fixture(args: &wf_kit::args::Parsed, url: &str, bearer: &str) -> Result<Value, String> {
    if !args.flag("cmla-fixture")
        || ["directory", "at", "watch", "flush"]
            .iter()
            .any(|key| args.flag(key))
        || (args.positional.is_empty() && args.val("ax").is_none())
    {
        return Err("Use --cmla-fixture with --ax <document>, a PNG, or both. Queue and override options are unavailable".into());
    }
    let runner = wf_kit::root::repo_root().join("clis/cmla/dist/CMLAFixture");
    let input = json!({
        "client": {"endpoint": format!("{}/agent/v1/socket", url.trim_end_matches('/')), "token": bearer},
        "newProblem": args.flag("new"),
        "ax": args.val("ax"),
        "image": args.positional.first(),
    });
    let output = waits::output_with_input(
        std::process::Command::new(runner).env_clear(),
        Some(input.to_string().as_bytes()),
        Duration::from_secs(50),
    )
    .map_err(|err| {
        format!("Build the macOS test client with clis/cmla/build.sh --fixture ({err})")
    })?;
    let reply: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Invalid CMLA test client response")?;
    if !output.status.success() || reply["ok"] != true {
        return Err(reply["error"]
            .as_str()
            .unwrap_or("CMLA fixture failed")
            .into());
    }
    Ok(reply)
}

pub fn run(args: &[String]) -> Option<i32> {
    let args = parse_spec(
        args,
        &Spec {
            values: &["url", "secret-env", "at", "directory", "ax"],
            flags: &["new", "watch", "flush", "cmla-fixture"],
            positional: Positional::AtMost(1),
            ..Spec::NONE
        },
    )?;
    let use_fixture = args.flag("cmla-fixture") || args.val("ax").is_some();
    if !use_fixture
        && (args.flag("new") && args.flag("at")
            || (args.positional.is_empty() && !args.flag("watch") && !args.flag("flush")))
    {
        return None;
    }
    let result = (|| -> Result<Value, String> {
        let url = args.val("url").ok_or("Pass --url ws://host:port")?;
        let bearer = std::env::var(args.val("secret-env").unwrap_or("RCA_BEARER"))
            .map_err(|_| "Missing device bearer")?;
        if use_fixture {
            return fixture(&args, url, &bearer);
        }
        let mut config = Config::new(url, bearer);
        config.connect_timeout = Duration::from_secs(2);
        config.call_timeout = Duration::from_secs(5);
        let folder = args
            .val("directory")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".local/state/rca/captures")
            });
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)
            .map_err(|e| e.to_string())?;
        let path = folder.join("outbox.json");
        let mut first = args.positional.first().map(String::as_str);
        loop {
            let result = deliver(
                &config,
                &path,
                first.take(),
                args.flag("new"),
                args.val("at"),
            )?;
            if !args.flag("watch") {
                return Ok(result);
            }
            waits::pace(
                "refresh the shared capture destination and retry offline screenshots",
                Duration::from_secs(2),
            );
        }
    })();
    match result {
        Ok(value) => {
            println!("{value}");
            Some(0)
        }
        Err(error) => {
            println!("{}", json!({"ok":false,"error":error}));
            Some(1)
        }
    }
}
