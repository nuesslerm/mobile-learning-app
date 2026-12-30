//! `wf ci live`: updates the one comment a CI run keeps on its pull request, which is the run's report as it stands (the same text `wf ci
//! comment` leaves when the run ends): every job that starts or finishes brings it up to date, so the pull request shows where the CI is,
//! with the stats of the stages done, without opening Actions. This run's comment is edited in place and the CI comments of older heads are pruned (`ci_comment::sync_live`).
use crate::infrastructure::ci_comment::{dashboard_url, redact, report, update_dashboard_comment, var, Env};
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { flags: &[], positional: Positional::AtMost(1), ..Spec::NONE };

fn attempt(start: bool) -> Result<Value, String> {
    if !start && dashboard_url().is_some() {
        // the comment only links to the dashboard for this commit, so a job in the middle of the run has nothing to change
        return Ok(json!({ "ok": true, "posted": false, "reason": "the comment links to the dashboard and changes only when a run starts or ends" }));
    }
    let env = Env::read()?;
    let Some((pr, head)) = env.host.open_change(&env.branch)? else { return Ok(json!({ "ok": true, "posted": false, "reason": "no open pull request for the branch" })) };
    if let Some(head) = head.as_deref().filter(|h| *h != env.sha) {
        return Ok(json!({ "ok": true, "posted": false, "reason": format!("superseded: head moved to {}", head.chars().take(7).collect::<String>()) }));
    }
    let (action, id) = update_dashboard_comment(&env, pr, head.as_deref(), |env| report(env).map(|report| report.body))?;
    Ok(json!({ "ok": true, "posted": true, "action": action, "commentId": id }))
}

fn bound() -> Duration {
    Duration::from_millis(var("WF_CI_LIVE_BOUND_MS").and_then(|v| v.parse().ok()).unwrap_or(15_000))
}

/// The comment is cosmetic: a slow GitHub (each request may wait 60 s) must not hold the job, so the worker is abandoned at the bound.
fn bounded(limit: Duration, start: bool) -> Result<Value, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(attempt(start));
    });
    rx.recv_timeout(limit).unwrap_or_else(|_| Err(format!("gave up after {}s: GitHub did not finish answering, the live comment is skipped", limit.as_secs_f32())))
}

/// The comment brought up to date once, bounded, as the answer of the verb: used by `wf ci failed` so a red step shows in the run's comment at once.
pub(crate) fn refresh() -> Value {
    bounded(bound(), false).unwrap_or_else(|reason| json!({ "ok": false, "posted": false, "reason": redact(&reason, &ci_host::job::token().unwrap_or_default()) }))
}

/// `wf ci live [start]` (`start` is the same, spelled for the job that begins the run). A failure to comment is reported and never fails
/// the step: exit 0 either way.
pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    if p.positional.first().is_some_and(|w| w != "start") {
        wf_kit::wf_err!("wf ci live: `start` or nothing, not {}", p.positional[0]);
        return Some(2);
    }
    let out = bounded(bound(), !p.positional.is_empty()).unwrap_or_else(|reason| {
        let reason = redact(&reason, &ci_host::job::token().unwrap_or_default());
        eprintln!("wf ci live: {reason}");
        json!({ "ok": false, "posted": false, "reason": reason })
    });
    println!("{out}");
    Some(0)
}
