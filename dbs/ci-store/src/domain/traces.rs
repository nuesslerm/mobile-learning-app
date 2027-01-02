//! What the spans of a run say: how often each use case ran, what it reached outside itself and the time it took on its own, and how long each screen took to show.
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::report::percentile;

/// The newest runs with traces that the report adds up.
pub const TRACE_RUNS: usize = 10;

/// One finished span as the trace receiver stored it.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceSpan {
    pub trace_id: String,
    pub span_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub service: String,
    pub start_ns: i64,
    pub end_ns: i64,
    /// `app.outcome`: ok, error or cancelled.
    pub outcome: Option<String>,
    pub screen: Option<String>,
    /// The platform the app names with its spans; a service names none.
    pub platform: Option<String>,
}

/// One use case of one service in one job: sums over its calls.
#[derive(Clone, Debug, PartialEq)]
pub struct CiUseCase {
    pub run_id: String,
    pub job: String,
    pub service: String,
    pub use_case: String,
    pub ts: i64,
    pub calls: i64,
    pub failed: i64,
    pub cancelled: i64,
    /// Calls out of the use case by kind: `database`, `http`, `model`, `program`, `socket`.
    pub io: BTreeMap<String, i64>,
    /// Milliseconds outside its calls out and the use cases it ran.
    pub own_ms: f64,
    pub total_ms: f64,
}

/// The samples of one timing (`fcp` or `lcp`) of one screen in one job.
#[derive(Clone, Debug, PartialEq)]
pub struct CiScreenTiming {
    pub run_id: String,
    pub job: String,
    pub platform: String,
    pub screen: String,
    pub timing: String,
    pub ts: i64,
    pub samples_ms: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiIoCalls {
    pub kind: String,
    pub calls: i64,
}

/// One use case over the report's runs; the times are means per call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiUseCaseFigures {
    pub service: String,
    pub use_case: String,
    pub calls: i64,
    pub failed: i64,
    pub cancelled: i64,
    pub io: Vec<CiIoCalls>,
    pub own_ms: f64,
    pub total_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTimingFigures {
    pub samples: i64,
    pub p50_ms: f64,
    pub p95_ms: f64,
}

/// One screen over the report's runs: its first paint and the paint after its last data call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiScreenFigures {
    pub platform: String,
    pub screen: String,
    pub fcp: Option<CiTimingFigures>,
    pub lcp: Option<CiTimingFigures>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTracesReport {
    /// Runs added up.
    pub runs: i64,
    pub use_cases: Vec<CiUseCaseFigures>,
    pub screens: Vec<CiScreenFigures>,
}

/// The kind of a call that leaves the process; none for any other span.
fn io_kind(name: &str) -> Option<&'static str> {
    [("db.", "database"), ("sea_orm.", "database"), ("http.client ", "http"), ("llm.", "model"), ("process.", "program"), ("socket.", "socket")]
        .into_iter()
        .find_map(|(prefix, kind)| name.starts_with(prefix).then_some(kind))
}

fn use_case_of(name: &str) -> Option<&str> {
    name.strip_prefix("app.")
}

fn ms(ns: i64) -> f64 {
    ns as f64 / 1e6
}

/// The time the intervals cover inside `from..to`; overlapping calls count once.
fn covered(mut intervals: Vec<(i64, i64)>, from: i64, to: i64) -> i64 {
    intervals.sort_unstable();
    let (mut sum, mut reached) = (0, from);
    for (start, end) in intervals {
        let (start, end) = (start.max(reached), end.min(to));
        if end > start {
            sum += end - start;
            reached = end;
        }
    }
    sum
}

type Children<'a> = HashMap<(&'a str, &'a str), Vec<&'a TraceSpan>>;

/// The calls out of a use case and the use cases it ran, whatever plain spans lie between; what happens inside either is theirs.
fn called_by<'a>(children: &Children<'a>, span: &'a TraceSpan) -> Vec<&'a TraceSpan> {
    let mut found = Vec::new();
    let mut open = vec![span];
    while let Some(parent) = open.pop() {
        for child in children.get(&(parent.trace_id.as_str(), parent.span_id.as_str())).into_iter().flatten() {
            if io_kind(&child.name).is_some() || use_case_of(&child.name).is_some() {
                found.push(*child);
            } else {
                open.push(child);
            }
        }
    }
    found
}

/// One row per service and use case among the spans of a job.
pub fn use_case_rows(run_id: &str, job: &str, ts: i64, spans: &[TraceSpan]) -> Vec<CiUseCase> {
    let mut children = Children::new();
    for span in spans {
        if let Some(parent) = &span.parent_id {
            children.entry((span.trace_id.as_str(), parent.as_str())).or_default().push(span);
        }
    }
    let mut rows = BTreeMap::<(&str, &str), CiUseCase>::new();
    for span in spans {
        let Some(use_case) = use_case_of(&span.name) else { continue };
        let row = rows.entry((span.service.as_str(), use_case)).or_insert_with(|| CiUseCase {
            run_id: run_id.into(), job: job.into(), service: span.service.clone(), use_case: use_case.into(), ts, calls: 0, failed: 0, cancelled: 0, io: BTreeMap::new(), own_ms: 0.0, total_ms: 0.0,
        });
        let called = called_by(&children, span);
        row.calls += 1;
        match span.outcome.as_deref() {
            Some("error") => row.failed += 1,
            Some("cancelled") => row.cancelled += 1,
            _ => {}
        }
        for kind in called.iter().filter_map(|c| io_kind(&c.name)) {
            *row.io.entry(kind.into()).or_default() += 1;
        }
        let total = span.end_ns - span.start_ns;
        row.total_ms += ms(total);
        row.own_ms += ms(total - covered(called.iter().map(|c| (c.start_ns, c.end_ns)).collect(), span.start_ns, span.end_ns));
    }
    rows.into_values().collect()
}

/// One row per platform, screen and timing among the spans of a job. A layout root is no screen.
pub fn screen_rows(run_id: &str, job: &str, ts: i64, spans: &[TraceSpan]) -> Vec<CiScreenTiming> {
    let mut rows = BTreeMap::<(&str, &str, &str), CiScreenTiming>::new();
    for span in spans {
        let (Some(timing), Some(screen)) = (span.name.strip_prefix("ui."), span.screen.as_deref()) else { continue };
        if !matches!(timing, "fcp" | "lcp") || screen.is_empty() || screen.ends_with("/_layout") {
            continue;
        }
        let platform = span.platform.as_deref().unwrap_or("unknown");
        rows.entry((platform, screen, timing))
            .or_insert_with(|| CiScreenTiming { run_id: run_id.into(), job: job.into(), platform: platform.into(), screen: screen.into(), timing: timing.into(), ts, samples_ms: Vec::new() })
            .samples_ms
            .push(ms(span.end_ns - span.start_ns));
    }
    rows.into_values().collect()
}

fn figures(mut samples: Vec<f64>) -> Option<CiTimingFigures> {
    samples.sort_by(f64::total_cmp);
    Some(CiTimingFigures { samples: samples.len() as i64, p50_ms: percentile(&samples, 0.5)?, p95_ms: percentile(&samples, 0.95)? })
}

fn use_case_figures(rows: &[CiUseCase]) -> Vec<CiUseCaseFigures> {
    let mut by_name = BTreeMap::<(&str, &str), Vec<&CiUseCase>>::new();
    for row in rows {
        by_name.entry((&row.service, &row.use_case)).or_default().push(row);
    }
    by_name
        .into_iter()
        .map(|((service, use_case), rows)| {
            let calls: i64 = rows.iter().map(|r| r.calls).sum();
            let mut io = BTreeMap::<&str, i64>::new();
            for (kind, n) in rows.iter().flat_map(|r| &r.io) {
                *io.entry(kind).or_default() += n;
            }
            let per_call = |sum: f64| sum / calls.max(1) as f64;
            CiUseCaseFigures {
                service: service.into(),
                use_case: use_case.into(),
                calls,
                failed: rows.iter().map(|r| r.failed).sum(),
                cancelled: rows.iter().map(|r| r.cancelled).sum(),
                io: io.into_iter().map(|(kind, calls)| CiIoCalls { kind: kind.into(), calls }).collect(),
                own_ms: per_call(rows.iter().map(|r| r.own_ms).sum()),
                total_ms: per_call(rows.iter().map(|r| r.total_ms).sum()),
            }
        })
        .collect()
}

fn screen_figures(rows: &[CiScreenTiming]) -> Vec<CiScreenFigures> {
    let mut by_screen = BTreeMap::<(&str, &str), (Vec<f64>, Vec<f64>)>::new();
    for row in rows {
        let (fcp, lcp) = by_screen.entry((&row.platform, &row.screen)).or_default();
        let samples = if row.timing == "fcp" { fcp } else { lcp };
        samples.extend(&row.samples_ms);
    }
    by_screen.into_iter().map(|((platform, screen), (fcp, lcp))| CiScreenFigures { platform: platform.into(), screen: screen.into(), fcp: figures(fcp), lcp: figures(lcp) }).collect()
}

/// The use cases and screens of the given runs added up; none when no run kept traces.
pub fn traces_report(use_cases: &[CiUseCase], screens: &[CiScreenTiming]) -> Option<CiTracesReport> {
    let mut runs: Vec<&str> = use_cases.iter().map(|r| r.run_id.as_str()).chain(screens.iter().map(|r| r.run_id.as_str())).collect();
    runs.sort_unstable();
    runs.dedup();
    (!runs.is_empty()).then(|| CiTracesReport { runs: runs.len() as i64, use_cases: use_case_figures(use_cases), screens: screen_figures(screens) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 1_000_000;

    fn span(id: &str, parent: Option<&str>, name: &str, from_ms: i64, to_ms: i64) -> TraceSpan {
        TraceSpan {
            trace_id: "t".into(), span_id: id.into(), parent_id: parent.map(Into::into), name: name.into(), service: "rca-service".into(),
            start_ns: from_ms * MS, end_ns: to_ms * MS, outcome: None, screen: None, platform: None,
        }
    }

    fn io(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
        pairs.iter().map(|(kind, n)| (kind.to_string(), *n)).collect()
    }

    #[test]
    fn given_a_use_case_with_overlapping_calls_when_counted_then_each_call_is_one_of_its_kind_and_own_time_is_what_no_call_covers() {
        // Given 100 ms with a database call, a program behind a plain span, and a request that overlaps both
        let spans = [
            span("a", None, "app.ShowPlan", 0, 100),
            span("b", Some("a"), "db.plans.get", 10, 30),
            span("b2", Some("b"), "sea_orm.query_all", 11, 29),
            span("c", Some("a"), "render", 20, 90),
            span("d", Some("c"), "process.run.git", 25, 45),
            span("e", Some("a"), "http.client GET /plans", 40, 60),
        ];

        // When the job's rows are made
        let rows = use_case_rows("1", "browser 1/6", 7, &spans);

        // Then the statement inside the database call is not a second call, and 10..60 is not its own time
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].use_case.as_str(), rows[0].calls), ("ShowPlan", 1));
        assert_eq!(rows[0].io, io(&[("database", 1), ("http", 1), ("program", 1)]));
        assert_eq!((rows[0].own_ms, rows[0].total_ms), (50.0, 100.0));
    }

    #[test]
    fn given_a_use_case_of_the_app_that_asks_a_service_when_counted_then_the_service_answers_for_its_own_calls() {
        // Given an app use case whose request starts a use case in the service, which reads the database
        let mut spans = vec![span("a", None, "app.LoadTasks", 0, 50), span("b", Some("a"), "http.client GET /tasks", 5, 45), span("c", Some("b"), "app.ListTasks", 10, 40), span("d", Some("c"), "db.tasks.list", 20, 30)];
        spans[0].service = "mla-tamagui".into();

        let rows = use_case_rows("1", "j", 7, &spans);

        // Then the app has one request and the service one database call
        let named: Vec<_> = rows.iter().map(|r| (r.service.as_str(), r.use_case.as_str(), r.io.clone(), r.own_ms)).collect();
        assert_eq!(named, [("mla-tamagui", "LoadTasks", io(&[("http", 1)]), 10.0), ("rca-service", "ListTasks", io(&[("database", 1)]), 20.0)]);
    }

    #[test]
    fn given_calls_that_failed_and_were_cancelled_over_two_runs_when_reported_then_they_are_added_up_and_times_are_per_call() {
        // Given one good call in run 1, and a failed and a cancelled one in run 2
        let outcome = |id: &str, outcome: &str, to: i64| TraceSpan { outcome: Some(outcome.into()), ..span(id, None, "app.Ask", 0, to) };
        let mut rows = use_case_rows("1", "j", 1, &[outcome("a", "ok", 10)]);
        rows.extend(use_case_rows("2", "j", 2, &[outcome("a", "error", 20), outcome("b", "cancelled", 30)]));

        let report = traces_report(&rows, &[]).unwrap();

        let ask = &report.use_cases[0];
        assert_eq!((report.runs, ask.calls, ask.failed, ask.cancelled, ask.total_ms), (2, 3, 1, 1, 20.0));
    }

    #[test]
    fn given_screens_of_two_jobs_when_reported_then_a_screen_has_both_timings_and_a_layout_is_left_out() {
        // Given a screen timed in two jobs, and the layout around it
        let paint = |id: &str, name: &str, screen: &str, to: i64| TraceSpan { screen: Some(screen.into()), platform: Some("web".into()), ..span(id, None, name, 0, to) };
        let mut rows = screen_rows("1", "a", 1, &[paint("1", "ui.fcp", "leetcode/library", 40), paint("2", "ui.lcp", "leetcode/library", 300), paint("3", "ui.fcp", "leetcode/_layout", 900)]);
        rows.extend(screen_rows("1", "b", 1, &[paint("1", "ui.fcp", "leetcode/library", 60)]));

        let report = traces_report(&[], &rows).unwrap();

        assert_eq!(
            report.screens,
            [CiScreenFigures {
                platform: "web".into(),
                screen: "leetcode/library".into(),
                fcp: Some(CiTimingFigures { samples: 2, p50_ms: 40.0, p95_ms: 60.0 }),
                lcp: Some(CiTimingFigures { samples: 1, p50_ms: 300.0, p95_ms: 300.0 }),
            }]
        );
    }

    #[test]
    fn given_no_traces_when_reported_then_there_is_no_report() {
        assert_eq!(traces_report(&[], &[]), None);
    }
}
