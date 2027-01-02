//! The "Cache problems" block of the CI comment: each cache restore or save of the run that failed, from the jobs' logs or the CI database.
use crate::infrastructure::ci_cache_health::{fields, get};
use crate::infrastructure::ci_comment::{cell, log_lines};
use ci_database::ci_db::CacheEvent;

/// A cache restore or save that did not work, as a job reported it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Problem {
    pub job: String,
    pub layer: String,
    pub phase: String,
    /// `error` or `timeout`.
    pub outcome: String,
    pub key: String,
    pub reason: String,
}

/// The problems the `cache.event` lines of the jobs' logs name: a restore or save that errored or timed out.
pub(crate) fn problems_in_logs(logs: &[(String, String)]) -> Vec<Problem> {
    let mut out = Vec::new();
    for (job, log) in logs {
        for line in log_lines(log) {
            if !line.contains("source=ci-cache") {
                continue;
            }
            let f = fields(&line);
            if get(&f, "msg") != "cache.event" {
                continue;
            }
            let outcome = get(&f, "outcome");
            if matches!(outcome, "error" | "timeout") {
                let key = [get(&f, "key"), get(&f, "matched_key")].into_iter().find(|k| !k.is_empty()).unwrap_or_default().to_string();
                out.push(Problem { job: job.clone(), layer: get(&f, "layer").to_string(), phase: get(&f, "phase").to_string(), outcome: outcome.to_string(), key, reason: get(&f, "reason").to_string() });
            }
        }
    }
    out
}

/// The problems the database's events hold for the run.
pub(crate) fn problems_in_events(events: &[CacheEvent]) -> Vec<Problem> {
    events
        .iter()
        .filter(|e| matches!(e.outcome.as_str(), "error" | "timeout"))
        .map(|e| Problem {
            job: if e.shard.is_empty() { e.job.clone() } else { format!("{} ({})", e.job, e.shard) },
            layer: e.layer.clone(),
            phase: e.phase.clone(),
            outcome: e.outcome.clone(),
            key: e.key_requested.clone().or_else(|| e.key_matched.clone()).unwrap_or_default(),
            reason: e.reason.clone().unwrap_or_default(),
        })
        .collect()
}

/// The "Cache problems" section: empty when nothing failed (the slot then says so), else the failed restores and saves.
pub(crate) fn problems_section(problems: &[Problem]) -> String {
    let mut problems = problems.to_vec();
    problems.sort();
    problems.dedup();
    if problems.is_empty() {
        return String::new();
    }
    let mut out = format!("\n{}\n\n🔴 **{} cache restore or save failed**\n\n| Layer | Job | What | Key | Reason |\n|---|---|---|---|---|\n", crate::ci_skeleton::CACHE_PROBLEMS, problems.len());
    for p in &problems {
        let what = if p.outcome == "error" { "failed" } else { "timed out" };
        out.push_str(&format!("| {} | {} | {} {what} | `{}` | {} |\n", cell(&p.layer), cell(&p.job), p.phase, cell(&p.key), cell(&p.reason)));
    }
    out.push('\n');
    out
}
