//! `wf ci cargo-timings <cargo-timing.html> --started-ms <ms>`: the crates a `cargo build --timings` compiled, one `CI_UNIT` span each, so a long
//! build step shows which crates it spent its time on. Every target of a crate (lib, build script, its run) is one span, first start to last end.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use wf_bucket::ci_db::UnitSpan;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["started-ms", "stage", "min-s"], positional: Positional::Exactly(1), ..Spec::NONE };

/// One crate's wall span in seconds since the build started.
#[derive(Debug, PartialEq)]
pub(crate) struct Crate {
    pub name: String,
    pub start_s: f64,
    pub end_s: f64,
}

/// The crates of cargo's timing page (its `UNIT_DATA` array), slowest first; a crate shorter than `min_s` is left out.
pub(crate) fn crates(html: &str, min_s: f64) -> Result<Vec<Crate>, String> {
    let start = html.find("UNIT_DATA = ").ok_or("no UNIT_DATA in the timing page")? + "UNIT_DATA = ".len();
    let end = html[start..].find("];").ok_or("UNIT_DATA is not closed")? + start + 1;
    let units: Vec<Value> = serde_json::from_str(&html[start..end]).map_err(|e| format!("UNIT_DATA: {e}"))?;
    let mut spans: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for unit in &units {
        let (Some(name), Some(at), Some(took)) = (unit["name"].as_str(), unit["start"].as_f64(), unit["duration"].as_f64()) else { continue };
        let span = spans.entry(name.to_string()).or_insert((at, at + took));
        *span = (span.0.min(at), span.1.max(at + took));
    }
    let mut out: Vec<Crate> = spans.into_iter().filter(|(_, (a, b))| b - a >= min_s).map(|(name, (start_s, end_s))| Crate { name, start_s, end_s }).collect();
    out.sort_by(|a, b| (b.end_s - b.start_s).total_cmp(&(a.end_s - a.start_s)).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

pub fn run(rest: &[String]) -> Option<i32> {
    let args = parse_spec(rest, &SPEC)?;
    let fail = |error: String| {
        println!("{}", json!({ "ok": false, "error": error, "next": "wf ci cargo-timings <target>/cargo-timings/cargo-timing.html --started-ms <epoch ms the build began>" }));
        Some(1)
    };
    let Some(started_ms) = args.val("started-ms").and_then(|v| v.parse::<i64>().ok()) else { return fail("--started-ms <epoch ms> is required".into()) };
    let stage = args.val("stage").unwrap_or("wf-build").to_string();
    let min_s = args.val("min-s").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
    let path = &args.positional[0];
    let html = match std::fs::read_to_string(path) {
        Ok(html) => html,
        Err(e) => return fail(format!("{path}: {e}")),
    };
    let found = match crates(&html, min_s) {
        Ok(found) => found,
        Err(e) => return fail(e),
    };
    let run = std::env::var("GITHUB_RUN_ID").unwrap_or_default();
    let job = crate::infrastructure::ci_units::row_job_of(&stage);
    let at = |s: f64| started_ms + (s * 1000.0).round() as i64;
    let spans: Vec<UnitSpan> = found
        .iter()
        .map(|c| UnitSpan {
            run: run.clone(),
            job: job.clone(),
            stage: stage.clone(),
            unit: format!("crate-{}", c.name),
            started_ms: at(c.start_s),
            ended_ms: Some(at(c.end_s)),
            ms: Some(at(c.end_s) - at(c.start_s)),
            outcome: "ran".to_string(),
        })
        .collect();
    let recorded = !run.is_empty() && wf_bucket::ci_db::record_units_local(&spans).unwrap_or_else(|why| {
        wf_kit::wf_err!("wf: ci units not recorded: {why}");
        false
    });
    let slowest: Vec<Value> = found.iter().take(5).map(|c| json!({ "crate": c.name, "s": ((c.end_s - c.start_s) * 10.0).round() / 10.0 })).collect();
    println!("{}", json!({ "ok": true, "stage": stage, "job": job, "crates": found.len(), "recorded": recorded, "slowest": slowest }));
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_of_a_crate_is_one_span_and_short_crates_are_left_out() {
        // Given a timing page where serde has a build script run and a lib, and a tiny crate takes half a second
        let html = r#"<script>const UNIT_DATA = [
  {"i":0,"name":"serde","start":0.5,"duration":1.0},
  {"i":1,"name":"serde","start":2.0,"duration":3.5},
  {"i":2,"name":"tiny","start":0.1,"duration":0.5},
  {"i":3,"name":"wf","start":6.0,"duration":40.0}
];
const CONCURRENCY_DATA = [];</script>"#;

        // When the crates are read with a one-second floor
        let found = crates(html, 1.0).unwrap();

        // Then serde spans its first start to its last end, the tiny crate is gone, and the slowest comes first
        assert_eq!(found, vec![Crate { name: "wf".into(), start_s: 6.0, end_s: 46.0 }, Crate { name: "serde".into(), start_s: 0.5, end_s: 5.5 }]);
    }

    #[test]
    fn a_page_without_unit_data_is_an_error() {
        // Given a page that is not a cargo timing page, when it is read, then the error names what is missing
        assert_eq!(crates("<html></html>", 1.0).unwrap_err(), "no UNIT_DATA in the timing page");
    }
}
