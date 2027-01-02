//! The result of a run as `RunResult` is serialised.
use crate::application::ports::runs::AttemptHost;
use rca_ladder::ladder::Verdict;
use rca_ladder::run::{AttemptOutput, AttemptRecord, RunOutcome};
use serde_json::{json, Value};

fn verdict_json(verdict: &Verdict) -> Value {
    if verdict.ok {
        return json!({ "ok": true });
    }
    json!({ "ok": false, "failureClass": verdict.failure_class, "reason": verdict.reason })
}

fn attempt_json(attempt: &AttemptRecord) -> Value {
    let mut choice = json!({ "model": attempt.model });
    if let Some(pool) = &attempt.pool {
        choice["pool"] = json!(pool);
    }
    let mut out = json!({ "index": attempt.index, "choice": choice });
    if let Some((by, reason)) = &attempt.skipped {
        out["skipped"] = json!({ "by": by, "reason": reason });
    }
    if let Some(verdict) = &attempt.verdict {
        out["verdict"] = verdict_json(verdict);
    }
    out
}

fn output_json(output: &AttemptOutput, diff: Option<String>) -> Value {
    let mut out = json!({ "text": output.text, "toolEvents": output.tool_events, "structured": output.structured });
    if let Some(diff) = diff {
        out["diffStat"] = json!(diff);
    }
    if let Some((class, message)) = &output.error {
        out["error"] = json!({ "failureClass": class, "message": message });
    }
    out
}

pub(super) fn result_json(outcome: &RunOutcome, host: &dyn AttemptHost) -> Value {
    let attempts: Vec<Value> = outcome.attempts.iter().map(attempt_json).collect();
    let last_ran = outcome.attempts.iter().rev().find(|a| a.skipped.is_none()).map(|a| a.index);
    let output = outcome.last_output.as_ref().map(|o| output_json(o, last_ran.and_then(|i| host.diff(i))));
    match (outcome.ok, outcome.ok_attempt, output) {
        (true, Some(ok), Some(output)) => json!({ "ok": true, "output": output, "attempt": attempt_json(&outcome.attempts[ok]), "attempts": attempts }),
        (_, _, output) => {
            let mut out = json!({ "ok": false, "attempts": attempts });
            if let Some(output) = output {
                out["lastOutput"] = output;
            }
            if outcome.ladder_exhausted {
                out["reason"] = json!("ladder-exhausted");
            }
            out
        }
    }
}
