use serde_json::{json, Value};
use std::path::Path;

const PAGE: &str = include_str!("../../data/rca/replay.html");
const CSS: &str = include_str!("../../data/rca/replay.css");
const JS: &str = include_str!("../../data/rca/replay.mts");

fn page(runs: &[Value]) -> String {
    let data = json!(runs).to_string().replace('<', "\\u003c");
    PAGE.replace("/* CSS */", CSS)
        .replace("/* JS */", JS)
        .replace("/* RUNS */", &data)
}

fn write(path: &Path, body: &str) -> Result<(), String> {
    std::fs::write(path, body).map_err(|e| format!("{}: {e}", path.display()))
}

fn timing(report: &Value, trace: &Value) -> Result<Vec<Value>, String> {
    let mut spans = Vec::new();
    for span in trace["spans"].as_array().into_iter().flatten() {
        let start = span["startMs"].as_i64();
        let end = span["endMs"].as_i64();
        if start.is_none() || end.is_none() || end < start || !span["name"].is_string() {
            return Err(
                "rca.json requires a name and increasing integer startMs and endMs per span".into(),
            );
        }
        let request = span["requestId"].as_str().filter(|id| {
            id.len() == 36
                && id.bytes().enumerate().all(|(i, b)| match i {
                    8 | 13 | 18 | 23 => b == b'-',
                    _ => b.is_ascii_hexdigit(),
                })
        });
        spans.push(
            json!({"name":span["name"],"kind":span["kind"].as_str().unwrap_or("stream"),
            "requestId":request,"startMs":start,"endMs":end,"detail":span["detail"].as_str(),"failed":span["failed"]==true}),
        );
    }
    let mut waits = trace["waits"].as_array().into_iter().flatten();
    for entry in report["timing"]["timeline"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if entry["kind"] != "call" && entry["kind"] != "phase" {
            continue;
        }
        let (Some(t), Some(ms), Some(name)) = (
            entry["t0"].as_i64(),
            entry["ms"].as_i64(),
            entry["name"].as_str(),
        ) else {
            continue;
        };
        if name == "script" || ms < 0 {
            continue;
        }
        let wait = if name.starts_with("extended_wait_until") {
            waits.next().unwrap_or(&Value::Null)
        } else {
            &Value::Null
        };
        spans.push(json!({"name":wait["name"].as_str().unwrap_or(name),"detail":wait["detail"].as_str(),"kind":"device","startMs":t,"endMs":t.saturating_add(ms),"failed":entry["outcome"]=="error"}));
    }
    Ok(spans)
}

pub(super) fn attach(folder: &Path, report: &Value, bundle: &mut Value) -> Result<u64, String> {
    let Some(path) = bundle["recordings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find(|f| matches!(*f, "run.mp4" | "run.webm" | "rec/run.mp4" | "rec/run.webm"))
    else {
        return Ok(0);
    };
    let script = report["script"].as_str().unwrap_or_default();
    let name = script.rsplit('/').next().unwrap_or_default();
    let has_trace = bundle["files"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|f| f["path"] == "rca.json");
    let automatic = script
        .split(['/', '-', '_', '.'])
        .any(|s| matches!(s, "reader" | "rca" | "cmla"));
    if !automatic && !has_trace {
        return Ok(0);
    }
    let trace: Value = if has_trace {
        let data = std::fs::read(folder.join("rca.json")).map_err(|e| e.to_string())?;
        let data: Value = serde_json::from_slice(&data).map_err(|e| format!("rca.json: {e}"))?;
        if !data["spans"].is_array() {
            return Err("rca.json needs a spans array".into());
        }
        data
    } else {
        Value::Null
    };
    let origin = report["timing"]["timeline"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["name"] == "recordStart")
        .and_then(|e| e["t0"].as_i64());
    let run = json!({
        "id":bundle["runId"], "title":trace["title"].as_str().unwrap_or(name),
        "status":bundle["verdict"], "device":bundle["harness"], "sha":bundle["sha"],
        "video":path,"screen":report["screen"],"report":bundle["report"]["html"], "duration":report["durationS"],
        "offset":trace["videoStartMs"].as_i64().or(origin), "origin":trace["originMs"].as_i64(),
        "masked":trace["masked"]==true, "spans":timing(report,&trace)?, "started": report["started"]
    });
    let mut size = 0;
    for (file, body, kind) in [
        ("replay.json", run.to_string(), "application/json"),
        ("rca.html", page(&[run]), "text/html"),
    ] {
        write(&folder.join(file), &body)?;
        size += body.len() as u64;
        bundle["files"]
            .as_array_mut()
            .expect("bundle files")
            .push(json!({"path":file,"url":file,"bytes":body.len(),"type":kind}));
    }
    bundle["replay"] = json!("rca.html");
    Ok(size)
}

pub(super) fn catalog(root: &Path, index: &Value) -> Result<(), String> {
    let mut runs = Vec::new();
    for row in index["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["replay"] == "rca.html")
    {
        let Some(id) = row["runId"].as_str().filter(|s| {
            s.starts_with("run-") && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        }) else {
            continue;
        };
        let Some(mut run) = std::fs::read(root.join(id).join("replay.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            continue;
        };
        if run["id"] != id {
            continue;
        }
        for key in ["video", "report"] {
            if let Some(path) = run[key].as_str() {
                run[key] = json!(format!("{id}/{path}"));
            }
        }
        runs.push(run);
    }
    if !runs.is_empty() {
        write(&root.join("rca.html"), &page(&runs))?;
    }
    Ok(())
}
