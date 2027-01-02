//! Only Reader timing metadata crosses from the service log to the private dashboard.
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LIMIT: usize = 100;

fn timing(event: Value) -> Option<Value> {
    let complete = match event["event"].as_str()? {
        "reader.model_attempt" => true,
        "reader.model_progress" | "reader.provider_started" => false,
        _ => return None,
    };
    let id = event["request_id"].as_str()?;
    if id.is_empty() || id.len() > 80 || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return None;
    }
    let parts: Value = serde_json::from_str(event["parts"].as_str().unwrap_or("{}")).ok()?;
    let mut sections = json!({});
    for key in [
        "Question",
        "Answer",
        "Code",
        "Cost",
        "Example",
        "Takeaway",
        "Walkthrough",
    ] {
        if let Some(start) = parts[key]["start_ms"].as_u64() {
            sections[key] = json!({"start":start, "first":parts[key]["first_ms"].as_u64(), "end":parts[key]["finish_ms"].as_u64()});
        }
    }
    let model = event["model"]
        .as_str()
        .or_else(|| event["actual_model"].as_str());
    let role = event["role"].as_str();
    let answer = event["answer"].as_str().filter(|s| {
        s.len() == 36 && s.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
    });
    Some(json!({
        "level":event["level"].as_u64(), "answer":answer, "generation":event["generation"].as_u64(), "repair":event["repair"].as_bool(),
        "role":role, "failure":event["failure"].as_str(),
        "providerStarted":event["event"]=="reader.provider_started", "activity":event["first_activity_ms"].as_u64(),
        "id":id, "at":event["timestamp"].as_str()?, "model":model, "effort":event["variant"].as_str(),
        "input":event["input"].as_str(), "followUp":if role==Some("route") {Some(true)} else {event["follow_up"].as_bool()},
        "start":event["start_ms"].as_u64(), "first":event["first_ms"].as_u64(),
        "elapsed":event["elapsed_ms"].as_u64().or_else(|| event["end_ms"].as_u64()),
        "outcome":if complete {event["outcome"].as_str().unwrap_or("unknown")} else {"running"},
        "outputTokens":event["output_tokens"].as_u64(), "sections":sections
    }))
}

fn update(rows: &mut VecDeque<Value>, event: Value) -> bool {
    if event["event"] == "reader.executor_input" {
        if let Some(old) = rows.iter_mut().find(|r| r["id"] == event["request_id"]) {
            let bytes = event["line_bytes"].as_u64().unwrap_or_default();
            if bytes > old["bytes"].as_u64().unwrap_or_default() {
                old["sentAt"] = json!(event["timestamp"].as_str());
                old["bytes"] = json!(bytes);
                old["images"] = json!(event["images"].as_u64());
                return true;
            }
        }
        return false;
    }
    let Some(mut row) = timing(event) else {
        return false;
    };
    if let Some(old) = rows.iter_mut().find(|r| r["id"] == row["id"]) {
        if old["outcome"] != "running" {
            return false;
        }
        if row["providerStarted"] == true {
            old["providerStarted"] = json!(true);
            old["providerAt"] = row["at"].clone();
            return true;
        }
        for key in ["providerStarted", "providerAt", "sentAt", "bytes", "images"] {
            row[key] = old[key].clone();
        }
        *old = row;
    } else {
        rows.push_front(row);
        rows.truncate(LIMIT);
    }
    true
}

fn log_event(line: &[u8]) -> Option<Value> {
    if let Ok(value) = serde_json::from_slice(line) {
        return Some(value);
    }
    // Older money amounts could be logged as 0.[REDACTED], invalidating the terminal event.
    static COST: std::sync::LazyLock<regex::bytes::Regex> = std::sync::LazyLock::new(|| {
        regex::bytes::Regex::new(r#","reported_cost":[0-9.]*\[REDACTED\]"#).unwrap()
    });
    let repaired = COST.replace(line, &b",\"reported_cost\":null"[..]);
    serde_json::from_slice(&repaired).ok()
}

fn publish(log: &Path, root: &Path, follow: bool) -> Result<(), String> {
    let mut input = BufReader::new(File::open(log).map_err(|e| e.to_string())?);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    if !root.join("trends.html").exists() {
        super::reader_replay::dashboard(root, &[])?;
    }
    let mut rows = VecDeque::new();
    let mut line = Vec::new();
    let mut last_write = None;
    let mut position = 0;
    loop {
        let mut changed = false;
        while let n @ 1.. = input
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?
        {
            position += n as u64;
            if follow && !line.ends_with(b"\n") {
                break;
            }
            if let Some(event) = log_event(&line) {
                changed |= update(&mut rows, event);
            }
            line.clear();
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_millis();
        if changed || last_write.is_none_or(|t| now.saturating_sub(t) >= 5000) {
            let tmp = root.join("latest.json.tmp");
            let body = json!({"updated":now,"following":follow,"entries":rows});
            fs::write(&tmp, body.to_string())
                .and_then(|_| fs::rename(tmp, root.join("latest.json")))
                .map_err(|e| e.to_string())?;
            if last_write.is_none() {
                println!(
                    "{}",
                    json!({"entries":rows.len(),"following":follow,"page":root.join("trends.html")})
                );
            }
            last_write = Some(now);
        }
        if !follow {
            return Ok(());
        }
        let original = input.get_ref().metadata().map_err(|e| e.to_string())?;
        // A quiet log still needs a heartbeat so an offline collector is visible.
        let Ok(current) = waits::wait_until("Reader log changes", Duration::from_secs(5), || {
            fs::metadata(log)
                .ok()
                .filter(|m| m.len() != position || m.created().ok() != original.created().ok())
        }) else {
            continue;
        };
        if current.len() < position || current.created().ok() != original.created().ok() {
            input = BufReader::new(File::open(log).map_err(|e| e.to_string())?);
            position = 0;
            line.clear();
        }
    }
}

pub(crate) fn run(log: Option<&str>, out: Option<&str>, follow: bool) -> i32 {
    let result = match (log, out) {
        (Some(file), Some(dir)) => publish(Path::new(file), Path::new(dir), follow),
        _ => Err(
            "Use wf test publish --reader-log <service.log> --out <private folder> [--follow]"
                .into(),
        ),
    };
    if let Err(error) = result {
        println!("{}", json!({"error":error}));
        return 1;
    }
    0
}
