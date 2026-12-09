//! The generic row tables of the CI database: a test harness result, one usage row per `wf` command, and a health report kept whole. Writers hand over JSON objects;
//! each key lands in the column of its name, and a key with no column is kept in `extra`, so nothing a writer sends is lost.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TestResult {
    pub key: String,
    pub ts: i64,
    pub run_id: Option<String>,
    pub harness: Option<String>,
    pub suite_or_runbook: Option<String>,
    pub job_id: Option<String>,
    pub sha: Option<String>,
    pub metro_commit: Option<String>,
    pub verdict: Option<String>,
    pub exit_code: Option<i64>,
    pub duration_s: Option<f64>,
    pub attempt: Option<i64>,
    pub retry_reason: Option<String>,
    pub device_or_screen: Option<String>,
    pub platform: Option<String>,
    pub ran_on: Option<String>,
    pub steps: Option<i64>,
    pub screenshots: Option<i64>,
    pub recordings: Option<i64>,
    pub goldens_total: Option<i64>,
    pub goldens_failed: Option<i64>,
    pub warnings: Option<i64>,
    pub debug_hits: Option<i64>,
    pub tests_total: Option<i64>,
    pub tests_failed: Option<i64>,
    pub report_path: Option<String>,
    pub timing_json: Option<String>,
    pub note: Option<String>,
    pub extra: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WfUsage {
    pub key: String,
    pub ts: i64,
    pub command: Option<String>,
    pub exit_code: Option<i64>,
    pub duration_ms: Option<i64>,
    pub error: Option<String>,
    pub wf_version: Option<String>,
    pub os: Option<String>,
    pub extra: Option<String>,
}

/// A health report keeps its whole JSON object as text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HealthReport {
    pub key: String,
    pub ts: i64,
    pub row: String,
}

fn text(row: &Map<String, Value>, name: &str) -> Option<String> {
    match row.get(name)? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn int(row: &Map<String, Value>, name: &str) -> Option<i64> {
    match row.get(name)? {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        _ => None,
    }
}

fn real(row: &Map<String, Value>, name: &str) -> Option<f64> {
    row.get(name)?.as_f64()
}

/// The keys no column holds, as a JSON object; `None` when every key has a column.
fn extra_of(row: &Map<String, Value>, columns: &[&str]) -> Option<String> {
    let rest: Map<String, Value> = row.iter().filter(|(k, _)| !columns.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    (!rest.is_empty()).then(|| Value::Object(rest).to_string())
}

const TEST_RESULT_COLUMNS: [&str; 26] = [
    "run_id", "harness", "suite_or_runbook", "job_id", "sha", "metro_commit", "verdict", "exit_code", "duration_s", "attempt", "retry_reason", "device_or_screen", "platform", "ran_on", "steps",
    "screenshots", "recordings", "goldens_total", "goldens_failed", "warnings", "debug_hits", "tests_total", "tests_failed", "report_path", "timing_json", "note",
];

const WF_USAGE_COLUMNS: [&str; 6] = ["command", "exit_code", "duration_ms", "error", "wf_version", "os"];

impl TestResult {
    pub fn from_json(key: String, ts: i64, row: &Map<String, Value>) -> Self {
        Self {
            key,
            ts,
            run_id: text(row, "run_id"),
            harness: text(row, "harness"),
            suite_or_runbook: text(row, "suite_or_runbook"),
            job_id: text(row, "job_id"),
            sha: text(row, "sha"),
            metro_commit: text(row, "metro_commit"),
            verdict: text(row, "verdict"),
            exit_code: int(row, "exit_code"),
            duration_s: real(row, "duration_s"),
            attempt: int(row, "attempt"),
            retry_reason: text(row, "retry_reason"),
            device_or_screen: text(row, "device_or_screen"),
            platform: text(row, "platform"),
            ran_on: text(row, "ran_on"),
            steps: int(row, "steps"),
            screenshots: int(row, "screenshots"),
            recordings: int(row, "recordings"),
            goldens_total: int(row, "goldens_total"),
            goldens_failed: int(row, "goldens_failed"),
            warnings: int(row, "warnings"),
            debug_hits: int(row, "debug_hits"),
            tests_total: int(row, "tests_total"),
            tests_failed: int(row, "tests_failed"),
            report_path: text(row, "report_path"),
            timing_json: text(row, "timing_json"),
            note: text(row, "note"),
            extra: extra_of(row, &TEST_RESULT_COLUMNS),
        }
    }
}

impl WfUsage {
    pub fn from_json(key: String, ts: i64, row: &Map<String, Value>) -> Self {
        Self {
            key,
            ts,
            command: text(row, "command"),
            exit_code: int(row, "exit_code"),
            duration_ms: int(row, "duration_ms"),
            error: text(row, "error"),
            wf_version: text(row, "wf_version"),
            os: text(row, "os"),
            extra: extra_of(row, &WF_USAGE_COLUMNS),
        }
    }
}

impl HealthReport {
    pub fn from_json(key: String, ts: i64, row: &Map<String, Value>) -> Self {
        Self { key, ts, row: Value::Object(row.clone()).to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(json: &str) -> Map<String, Value> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn given_a_usage_object_with_an_unknown_key_when_converted_then_known_keys_are_fields_and_the_rest_is_extra() {
        let row = object(r#"{"command":"ci comment","exit_code":0,"duration_ms":19927,"error":null,"os":"linux","new_field":true}"#);
        let usage = WfUsage::from_json("k".into(), 5, &row);
        assert_eq!((usage.command.as_deref(), usage.duration_ms, usage.error, usage.extra.as_deref()), (Some("ci comment"), Some(19927), None, Some(r#"{"new_field":true}"#)));
    }

    #[test]
    fn given_a_test_result_object_when_converted_then_numbers_keep_their_type_and_a_number_in_a_text_field_becomes_text() {
        let row = object(r#"{"run_id":123,"verdict":"fail","duration_s":1.5,"attempt":2,"custom":"x"}"#);
        let result = TestResult::from_json("k".into(), 1, &row);
        assert_eq!((result.run_id.as_deref(), result.verdict.as_deref(), result.duration_s, result.attempt, result.extra.as_deref()), (Some("123"), Some("fail"), Some(1.5), Some(2), Some(r#"{"custom":"x"}"#)));
    }

    #[test]
    fn given_a_health_report_object_when_converted_then_the_whole_object_is_kept_as_text() {
        let report = HealthReport::from_json("k".into(), 1, &object(r#"{"a":1}"#));
        assert_eq!(report.row, r#"{"a":1}"#);
    }
}
