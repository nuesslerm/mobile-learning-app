use serde_json::{json, Value};
use wf_bucket::ci_db::{self, Connection, Working};

const EVIDENCE: &str = "
    SELECT RUN_ID AS runId, WORKFLOW AS workflow, WALL_S AS wallSeconds,
           RUNNER_S AS runnerSeconds, QUEUE_S_TOTAL AS queueSeconds
    FROM CI_RUN
    WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
    ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 300";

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
    let local = Connection::open(path).map_err(|error| error.to_string())?;
    ci_db::ensure_ledger(&local)?;
    let skip = |reason| Ok(json!({ "ok": true, "recorded": false, "reason": reason }));
    let Some(current) = ci_db::query(&local, EVIDENCE)?.into_iter().find(|row| row["runId"] == run) else {
        return skip("no completed job timings");
    };
    let history = work.connect()?;
    ci_db::ensure_ledger(&history)?;
    for db in [&history, &local] {
        let exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM CI_RUN WHERE RUN_ID = ?1 AND SUGGESTION IS NOT NULL)", [&run], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if exists {
            return skip("suggestion already recorded");
        }
    }
    let Some(baseline) = ci_db::query(&history, EVIDENCE)?.into_iter().find(|row| {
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
    let path = local.path().map(std::path::PathBuf::from).ok_or("timings have not been recorded")?;
    drop((local, history));
    ci_db::record_run_suggestion_at(&path, &run, baseline_id, &suggestion)?;
    Ok(json!({ "ok": true, "recorded": true, "runId": run, "baselineRunId": baseline_id }))
}

fn opencode(model: &str, prompt: &str) -> Result<String, String> {
    let key = "OPENCODE_GO_API_KEY";
    let token = secrets::load_values(&[key]).remove(key).flatten().ok_or("OpenCode provider key is unavailable")?;
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let output = std::process::Command::new("opencode")
        .current_dir(temp.path()).env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", temp.path()).env("OPENCODE_API_KEY", token)
        .env("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"deny"},"autoupdate":false,"share":"disabled"}"#)
        .args(["run", "--model", model, "--format", "json", prompt])
        .output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("OpenCode did not return a suggestion".into());
    }
    suggestion_text(&String::from_utf8_lossy(&output.stdout))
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
