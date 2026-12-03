use serde_json::{json, Value};
use wf_bucket::ci_db::{self, Connection, Working};

const EVIDENCE: &str = "
    SELECT RUN_ID AS runId, WORKFLOW AS workflow, WALL_S AS wallSeconds,
           RUNNER_S AS runnerSeconds, QUEUE_S_TOTAL AS queueSeconds
    FROM CI_RUN_PROFILE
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
        let exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM CI_DASHBOARD_SUGGESTIONS WHERE RUN_ID = ?1)", [&run], |row| row.get(0))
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
    let wf = std::env::current_exe().map_err(|error| error.to_string())?;
    let output = std::process::Command::new(wf).env("WF_USAGE", "off")
        .args(["rca", "ask", "--agent", "read-only", "--model", model, "--", &prompt])
        .output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("OpenCode did not return a suggestion".into());
    }
    let suggestion = String::from_utf8_lossy(&output.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    if suggestion.is_empty() || suggestion.chars().count() > 320 {
        return Err("OpenCode returned an empty or oversized suggestion".into());
    }
    let baseline_id = baseline["runId"].as_str().ok_or("baseline run ID is missing")?;
    local.execute(
        "INSERT OR IGNORE INTO CI_DASHBOARD_SUGGESTIONS VALUES (?1, ?2, ?3)",
        (&run, baseline_id, suggestion),
    ).map_err(|error| error.to_string())?;
    Ok(json!({ "ok": true, "recorded": true, "runId": run, "baselineRunId": baseline_id }))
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
}
