use serde_json::{json, Value};
use std::time::Duration;
use wf_bucket::ci_db::{self, Working};

fn meaningful(before: &Value, after: &Value) -> bool {
    ["wallSeconds", "runnerSeconds", "queueSeconds"].iter().any(|metric| {
        before[metric].as_f64().zip(after[metric].as_f64()).is_some_and(|(previous, current)| {
            (previous - current).abs() >= 20.0_f64.max(previous * 0.15)
        })
    })
}

pub fn record(work: Working, model: &str) -> Result<Value, String> {
    let run = std::env::var("GITHUB_RUN_ID").map_err(|_| "GITHUB_RUN_ID is required")?;
    let path = ci_db::local_path().filter(|path| path.is_file()).ok_or("timings have not been recorded")?;
    let skip = |reason| Ok(json!({ "ok": true, "recorded": false, "reason": reason }));
    let Some(current) = ci_db::run_evidence_at(&path)?.into_iter().find(|row| row["runId"] == run) else {
        return skip("no completed job timings");
    };
    for db in [&work.path, &path] {
        if ci_db::run_has_suggestion_at(db, &run)? {
            return skip("suggestion already recorded");
        }
    }
    let Some(baseline) = ci_db::run_evidence_at(&work.path)?.into_iter().find(|row| {
        row["workflow"] == current["workflow"] && row["runId"].as_str().and_then(|id| id.parse::<u64>().ok()) < run.parse::<u64>().ok()
    }) else {
        return skip("no comparable workflow");
    };
    if !meaningful(&baseline, &current) {
        return skip("no meaningful timing change");
    }
    let public = |row: &Value| json!({
        "runId": row["runId"], "wallSeconds": row["wallSeconds"],
        "runnerSeconds": row["runnerSeconds"], "queueSeconds": row["queueSeconds"],
    });
    let evidence = json!({ "baseline": public(&baseline), "current": public(&current) });
    let prompt = format!("Write one actionable CI optimization investigation for this public dashboard. Use only these two observations. State the measurement that changed and suggest what to compare next. Do not infer the cause or invent evidence. Output one plain-text sentence of at most 240 characters. {evidence}");
    let suggestion = opencode(model, &prompt)?;
    let baseline_id = baseline["runId"].as_str().ok_or("baseline run ID is missing")?;
    ci_db::record_run_suggestion_at(&path, &run, baseline_id, &suggestion)?;
    Ok(json!({ "ok": true, "recorded": true, "runId": run, "baselineRunId": baseline_id }))
}

const ANSWER_DEADLINE: Duration = Duration::from_secs(90);

fn opencode(model: &str, prompt: &str) -> Result<String, String> {
    let key = "OPENCODE_GO_API_KEY";
    let token = secrets::load_values(&[key]).remove(key).flatten().ok_or("OpenCode provider key is unavailable")?;
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let mut child = std::process::Command::new("opencode")
        .current_dir(temp.path()).env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", temp.path()).env("OPENCODE_API_KEY", token)
        .env("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"deny"},"autoupdate":false,"share":"disabled"}"#)
        .args(["run", "--model", model, "--format", "json", prompt])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .spawn().map_err(|error| error.to_string())?;
    let mut stdout = child.stdout.take().ok_or("OpenCode has no output")?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout, &mut text);
        text
    });
    // A provider that stalls must not hold the report step: the child is killed at the deadline (the step's own timeout never reached it, run 48811557991)
    let status = match waits::wait_until("OpenCode answers", ANSWER_DEADLINE, || child.try_wait().ok().flatten()) {
        Ok(status) => status,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("OpenCode did not answer in time".into());
        }
    };
    let events = reader.join().map_err(|_| "OpenCode output was unreadable".to_string())?;
    if !status.success() {
        return Err("OpenCode did not return a suggestion".into());
    }
    suggestion_text(&events)
}

fn suggestion_text(events: &str) -> Result<String, String> {
    let mut parts = Vec::new();
    for event in events.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        match event["type"].as_str() {
            Some("error") => return Err("OpenCode returned a provider error".into()),
            Some("text") => {
                if let Some(text) = event["part"]["text"].as_str() {
                    parts.push(text.to_string());
                }
            }
            _ => {}
        }
    }
    let text = parts.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || text.chars().count() > 320 {
        return Err("OpenCode returned an empty or oversized suggestion".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_workflow_timings_when_the_change_is_large_then_it_qualifies_for_a_suggestion() {
        let baseline = json!({ "wallSeconds": 400, "queueSeconds": 5 });
        assert!(!meaningful(&baseline, &json!({ "wallSeconds": 450, "queueSeconds": 18 })));
        assert!(meaningful(&baseline, &json!({ "wallSeconds": 460, "queueSeconds": 18 })));
        assert!(meaningful(&baseline, &json!({ "wallSeconds": 400, "queueSeconds": 25 })));
    }
    #[test]
    fn given_opencode_events_when_parsed_then_only_the_text_answer_is_published() {
        let events = r#"{"type":"step_start"}
{"type":"text","part":{"text":"Compare the shard timings."}}
{"type":"step_finish"}"#;
        assert_eq!(suggestion_text(events).unwrap(), "Compare the shard timings.");
        assert!(suggestion_text(r#"{"type":"error","error":{"data":{"message":"private"}}}"#).is_err());
    }

}
