//! `wf ci db traces <spans.sqlite>`: what the trace receiver of a job stored, as the job's rows of the CI database.
use ci_database::ci_db::{self, screen_rows, use_case_rows, Connection, TraceSpan};
use serde_json::{json, Value};
use std::path::Path;

const SPANS: &str = r#"SELECT s.trace_id, s.span_id, s.parent_id, s.name, s.start_ns, s.end_ns, o.service,
    json_extract(a.attributes, '$."app.outcome"') AS outcome, json_extract(a.attributes, '$.screen') AS screen, json_extract(a.attributes, '$.platform') AS platform
  FROM spans s LEFT JOIN span_attributes a USING (run_id, trace_id, span_id) LEFT JOIN span_sources o USING (run_id, trace_id, span_id)"#;

fn span(row: &Value) -> TraceSpan {
    let text = |key: &str| row[key].as_str().filter(|t| !t.is_empty()).map(str::to_string);
    TraceSpan {
        trace_id: text("trace_id").unwrap_or_default(),
        span_id: text("span_id").unwrap_or_default(),
        parent_id: text("parent_id"),
        name: text("name").unwrap_or_default(),
        service: text("service").unwrap_or_default(),
        start_ns: row["start_ns"].as_i64().unwrap_or_default(),
        end_ns: row["end_ns"].as_i64().unwrap_or_default(),
        outcome: text("outcome"),
        screen: text("screen"),
        platform: text("platform"),
    }
}

/// Writes the rows to `into`, or to the job's local database; without either they are only counted.
pub fn keep(spans: &Path, into: Option<&Path>) -> Result<Value, String> {
    // raw-sql: the receiver's own database, which no store port covers
    let spans: Vec<TraceSpan> = Connection::open_read_only(spans)?.query(SPANS)?.iter().map(span).collect();
    let run = ci_host::job::run().unwrap_or_else(|| "local".into());
    let job = ci_host::job::name().unwrap_or_else(|| "local".into());
    let now = wf_kit::time::now_ms() / 1000;
    let (use_cases, screens) = (use_case_rows(&run, &job, now, &spans), screen_rows(&run, &job, now, &spans));
    let recorded = ci_db::record_traces(into, &use_cases, &screens)?;
    Ok(json!({ "ok": true, "recorded": recorded, "spans": spans.len(), "useCases": use_cases.len(), "screens": screens.len() }))
}
