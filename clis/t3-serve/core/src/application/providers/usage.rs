//! What an account has used, and the reset credit it can spend.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::Op;
use serde_json::{Value, json};
use t3_contracts::time::iso;
use use_case::blocking::{Handler, Message};

const USAGE_CONTRACT_VERSION: u64 = 6;

fn usage_kind(instance: &str) -> Option<&'static str> {
    match instance {
        "claudeAgent" => Some("claude"),
        "codex" => Some("codex"),
        "opencode" => Some("opencode"),
        _ => None,
    }
}

fn is_day(day: &str) -> bool {
    let b = day.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

/// `provider.consumeResetCredit`: the credit the model API reset, when it has one.
pub struct SpendResetCredit<'a>(pub &'a Value);

impl Message for SpendResetCredit<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<SpendResetCredit<'_>> for Core {
    fn handle(&mut self, SpendResetCredit(payload): SpendResetCredit<'_>) -> Result<Value, QueryFailure> {
        let Some(instance) = payload.get("instanceId").and_then(Value::as_str).filter(|i| !i.is_empty()) else {
            return Err(QueryFailure::Error(json!({"_tag": "UsageLimitSourceError", "detail": "This server has no usage limit sources, only providers"})));
        };
        if self.configured_instance(instance, "consume-reset-credit").is_err() {
            return Err(QueryFailure::Error(json!({"_tag": "ProviderSetupError", "instanceId": instance, "operation": "consume-reset-credit", "detail": "Provider instance not found."})));
        }
        let spent = self.agent().run(&Op::ResetCredit { provider: instance.into() }).map_err(|e| QueryFailure::Error(json!({"_tag": "UsageLimitSourceError", "detail": e.message()})))?;
        // The account's own answer: a credit that was not spent is the account saying so, not a reset
        match spent["outcome"].as_str() {
            Some("reset") => Ok(json!({"outcome": "reset"})),
            other => Err(QueryFailure::Error(json!({"_tag": "UsageLimitSourceError", "detail": format!("The account did not reset a limit: {}", other.unwrap_or("no outcome").replace('_', " "))}))),
        }
    }
}

/// `server.getUsageSummary`: one source per provider, from what the accounts group knows of each. No token or cost bucket is kept: the CLIs
/// meter their own transcripts on the service's volume, which a mapper does not read.
pub struct ReadUsage<'a>(pub &'a Value);

impl Message for ReadUsage<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadUsage<'_>> for Core {
    fn handle(&mut self, ReadUsage(payload): ReadUsage<'_>) -> Result<Value, QueryFailure> {
        let (since, until, zone) = (field(payload, "sinceDay")?, field(payload, "untilDay")?, field(payload, "timeZone")?);
        for (key, day) in [("sinceDay", since), ("untilDay", until)] {
            if !is_day(day) {
                return Err(QueryFailure::Defect(format!("Expected a string matching the pattern ^\\d{{4}}-\\d{{2}}-\\d{{2}}$\n  at [\"{key}\"]")));
            }
        }
        if since > until {
            return Err(QueryFailure::Error(json!({"_tag": "UsageReadError", "reason": "invalidWindow", "detail": format!("{since} is after {until}")})));
        }
        let summary = self.agent().run(&Op::UsageSummary).map_err(|e| QueryFailure::Error(json!({"_tag": "UsageReadError", "reason": "scanFailed", "detail": e.message()})))?;
        let sources: Vec<Value> = summary["providers"].as_array().into_iter().flatten().filter_map(|row| {
            let instance = row["provider"].as_str()?;
            let kind = usage_kind(instance)?;
            let window = |name: &str, label: &str| row["limits"][name]["used_percent"].as_f64().map(|used| format!("{used}% of the {label} limit used"));
            let message = match (&row["limits"], row["limits_error"].as_str(), row["status"].as_str()) {
                (Value::Object(_), ..) => Some([window("session", "session"), window("weekly", "weekly")].into_iter().flatten().collect::<Vec<_>>().join(", ")).filter(|m| !m.is_empty()).or_else(|| Some("The account reports no windows".to_string())),
                (_, Some(why), _) => Some(format!("The account could not be asked: {why}")),
                (_, _, Some("signed_in")) => Some("The provider reports no usage".to_string()),
                _ => Some("The provider is signed out".to_string()),
            };
            Some(json!({
                "fingerprint": {"hostId": "rca", "provider": kind, "resolvedHomePath": format!("rca:{instance}"), "volumeId": ""},
                "status": if row["status"] == "signed_in" { "ok" } else { "missing" },
                "scannedFiles": 0, "skippedFiles": 0, "malformedRecords": 0, "distinctSessions": 0, "message": message,
            }))
        }).collect();
        Ok(json!({
            "contractVersion": USAGE_CONTRACT_VERSION, "readAt": iso(self.now_ms()), "timeZone": zone, "sinceDay": since, "untilDay": until,
            "buckets": [], "sources": sources,
            "pricing": {"status": "unavailable", "source": "rca", "fetchedAt": null, "knownModels": 0},
            "scanDurationMs": 0,
        }))
    }
}

impl Core {
    /// `server.refreshUsageRates`: rca keeps no price table, so the rates are never fresh.
    pub(crate) fn refresh_usage_rates(&self) -> Value {
        json!({"status": "unavailable", "source": "rca", "fetchedAt": null, "knownModels": 0})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_strings_when_checked_as_days_then_only_a_year_month_day_is_one() {
        // Given a date, a date with a time, a word and a date with other separators
        // Then only the first is a day
        assert!(is_day("2026-11-04"));
        assert!(!is_day("2026-11-04T00:00") && !is_day("yesterday") && !is_day("2026/11/04"));
    }
}
