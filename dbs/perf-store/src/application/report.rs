//! The report of `wf perf report`: for each journey on each platform the run, what it measured, the run it is compared to, what moved and the trend of every metric.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ports::{FrameQuery, MetricPoint, PerfReader, PerfReport, StoreError};
use super::regression::find_regressions;
use crate::domain::records::{FrameSeries, PerfRun, ProfileSample, Regression, ResourceSummary, Span};

pub const SCHEMA: i64 = 1;

/// A span with its depth in the tree it belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpanRow {
    pub depth: i64,
    #[serde(flatten)]
    #[ts(flatten)]
    pub span: Span,
}

/// One run of a metric: the value is the median of the run's samples.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrendPoint {
    pub run_id: String,
    pub sha: String,
    pub recorded_at: i64,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct JourneyReport {
    pub journey: String,
    pub platform: String,
    pub run: PerfRun,
    pub frames: Option<FrameSeries>,
    /// The screen and interaction summaries (the rows without a component).
    pub profile: Vec<ProfileSample>,
    pub resources: Option<ResourceSummary>,
    pub spans: Vec<SpanRow>,
    pub baseline: Option<PerfRun>,
    pub regressions: Vec<Regression>,
    /// Metric name to its newest points, oldest first, the run's own last.
    pub trend: BTreeMap<String, Vec<TrendPoint>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Summary {
    pub regressed: i64,
    pub improved: i64,
    pub same: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct PerfReportDocument {
    pub schema: i64,
    pub generated_at: i64,
    pub source: String,
    pub summary: Summary,
    pub reports: Vec<JourneyReport>,
}

/// The run a report is compared to.
#[derive(Clone, Debug, PartialEq)]
pub enum BaselineChoice {
    /// The run before it, measured the same way.
    Previous,
    /// The newest earlier hosted (`ci`) run measured the same way.
    Main,
    Run(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReportRequest {
    /// Only the runs of this CI run.
    pub ci_run: Option<String>,
    pub journey: Option<String>,
    pub platform: Option<String>,
    pub baseline: BaselineChoice,
    pub threshold_pct: f64,
    pub trend: usize,
}

fn is_earlier(run: &PerfRun, than: &PerfRun) -> bool {
    (run.recorded_at, &run.id) < (than.recorded_at, &than.id)
}

fn measured_alike(a: &PerfRun, b: &PerfRun) -> bool {
    (&a.platform, &a.journey, a.journey_version, &a.profile) == (&b.platform, &b.journey, b.journey_version, &b.profile)
}

/// The newest of `recent` (newest first) that is a hosted run before `run` and measured the same way.
pub fn main_baseline<'a>(run: &PerfRun, recent: &'a [PerfRun]) -> Option<&'a PerfRun> {
    recent.iter().find(|r| r.source == "ci" && is_earlier(r, run) && measured_alike(r, run))
}

/// The spans as a depth-first tree, siblings by start; a span whose parent is missing starts a tree of its own.
pub fn flatten_spans(spans: &[Span]) -> Vec<SpanRow> {
    let ids: BTreeSet<&str> = spans.iter().map(|s| s.span_id.as_str()).collect();
    let mut children: BTreeMap<Option<&str>, Vec<&Span>> = BTreeMap::new();
    for span in spans {
        let parent = span.parent_id.as_deref().filter(|p| ids.contains(p) && *p != span.span_id);
        children.entry(parent).or_default().push(span);
    }
    for siblings in children.values_mut() {
        siblings.sort_by(|a, b| (a.start_ms, &a.span_id).cmp(&(b.start_ms, &b.span_id)));
    }
    fn walk<'a>(parent: Option<&str>, depth: i64, children: &BTreeMap<Option<&'a str>, Vec<&'a Span>>, seen: &mut BTreeSet<&'a str>, out: &mut Vec<SpanRow>) {
        for span in children.get(&parent).into_iter().flatten() {
            if seen.insert(span.span_id.as_str()) {
                out.push(SpanRow { depth, span: (*span).clone() });
                walk(Some(span.span_id.as_str()), depth + 1, children, seen, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(None, 0, &children, &mut BTreeSet::new(), &mut out);
    out
}

/// The newest `limit` points of every metric measured the way `run` was, up to `run` itself, oldest first.
pub fn trend_of(points: &[MetricPoint], run: &PerfRun, limit: usize) -> BTreeMap<String, Vec<TrendPoint>> {
    let mut by_metric: BTreeMap<String, Vec<&MetricPoint>> = BTreeMap::new();
    for point in points.iter().filter(|p| p.run.source == run.source && measured_alike(&p.run, run) && !is_earlier(run, &p.run)) {
        by_metric.entry(point.metric.name.clone()).or_default().push(point);
    }
    by_metric
        .into_iter()
        .map(|(name, mut list)| {
            list.sort_by(|a, b| (b.run.recorded_at, &b.run.id).cmp(&(a.run.recorded_at, &a.run.id)));
            list.truncate(limit);
            let line = list.into_iter().rev().map(|p| TrendPoint { run_id: p.run.id.clone(), sha: p.run.app_sha.clone(), recorded_at: p.run.recorded_at, value: p.metric.median }).collect();
            (name, line)
        })
        .collect()
}

pub fn summarize(reports: &[JourneyReport]) -> Summary {
    let mut summary = Summary::default();
    for regression in reports.iter().flat_map(|r| &r.regressions) {
        match regression.verdict.as_str() {
            "regressed" => summary.regressed += 1,
            "improved" => summary.improved += 1,
            _ => summary.same += 1,
        }
    }
    summary
}

pub fn assemble(current: &PerfReport, baseline: Option<&PerfReport>, points: &[MetricPoint], threshold_pct: f64, trend: usize) -> JourneyReport {
    JourneyReport {
        journey: current.run.journey.clone(),
        platform: current.run.platform.clone(),
        run: current.run.clone(),
        frames: current.frames.clone(),
        profile: current.profile.iter().filter(|p| p.component.is_empty()).cloned().collect(),
        resources: current.resources.clone(),
        spans: flatten_spans(&current.spans),
        baseline: baseline.map(|b| b.run.clone()),
        regressions: baseline.map(|b| find_regressions(current, b, threshold_pct)).unwrap_or_default(),
        trend: trend_of(points, &current.run, trend),
    }
}

pub fn document(source: &str, generated_at: i64, reports: Vec<JourneyReport>) -> PerfReportDocument {
    PerfReportDocument { schema: SCHEMA, generated_at, source: source.to_string(), summary: summarize(&reports), reports }
}

fn matches(request: &ReportRequest, run: &PerfRun) -> bool {
    request.ci_run.as_deref().is_none_or(|id| run.ci_run_id == id)
}

/// Reads the runs the request selects and builds their reports; the newest run of each journey on each platform unless a CI run is named.
pub async fn build<R: PerfReader + ?Sized>(reader: &R, request: &ReportRequest) -> Result<Vec<JourneyReport>, StoreError> {
    let mut keys = reader.journeys().await?;
    keys.retain(|k| request.journey.as_ref().is_none_or(|j| *j == k.journey) && request.platform.as_ref().is_none_or(|p| *p == k.platform));
    let explicit = match &request.baseline {
        BaselineChoice::Run(id) => Some(reader.report(id).await?.ok_or_else(|| StoreError::NotFound(format!("baseline run {id} is not in the database")))?),
        _ => None,
    };
    let mut reports = Vec::new();
    for key in keys {
        let recent = reader.recent(&key.platform, &key.journey, 0).await?;
        let Some(newest) = recent.iter().find(|r| matches(request, r)) else { continue };
        let Some(current) = reader.report(&newest.id).await? else { continue };
        let baseline = match &request.baseline {
            BaselineChoice::Previous => reader.baseline(&current.run).await?,
            BaselineChoice::Main => match main_baseline(&current.run, &recent) {
                Some(found) => reader.report(&found.id).await?,
                None => None,
            },
            BaselineChoice::Run(_) => explicit.clone().filter(|b| b.run.platform == key.platform && b.run.journey == key.journey && b.run.id != current.run.id),
        };
        let query = FrameQuery { journey: Some(key.journey.clone()), platform: Some(key.platform.clone()), source: Some(current.run.source.clone()), ..FrameQuery::default() };
        let points = reader.metric_trend(&query).await?;
        reports.push(assemble(&current, baseline.as_ref(), &points, request.threshold_pct, request.trend));
    }
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::records::MetricSeries;

    fn run(id: &str, at: i64, source: &str) -> PerfRun {
        PerfRun { id: id.into(), ci_run_id: format!("ci-{id}"), job: "j".into(), journey: "editor".into(), platform: "android".into(), device: "emu".into(), skin: None, app_sha: format!("sha-{id}"), boot_ms: None, outcome: "passed".into(), recorded_at: at, journey_version: 1, source: source.into(), profile: "p".into(), build_id: None }
    }

    fn span(id: &str, parent: Option<&str>, start: i64) -> Span {
        Span { perf_run_id: "r".into(), span_id: id.into(), parent_id: parent.map(Into::into), name: id.into(), kind: "internal".into(), start_ms: start, duration_ms: 1, attrs_json: None }
    }

    fn point(id: &str, at: i64, value: f64) -> MetricPoint {
        MetricPoint { run: run(id, at, "ci"), metric: MetricSeries { name: "android.frameP95Ms".into(), unit: "ms".into(), median: value, min: value, max: value, samples: vec![value] } }
    }

    #[test]
    fn given_spans_with_children_and_an_orphan_when_flattened_then_each_follows_its_parent_with_its_depth() {
        let spans = [span("b", Some("a"), 5), span("a", None, 1), span("c", Some("b"), 6), span("orphan", Some("gone"), 9)];
        let rows = flatten_spans(&spans);
        assert_eq!(rows.iter().map(|r| (r.span.span_id.as_str(), r.depth)).collect::<Vec<_>>(), [("a", 0), ("b", 1), ("c", 2), ("orphan", 0)]);
    }

    #[test]
    fn given_spans_that_name_each_other_as_parents_when_flattened_then_it_ends_and_keeps_each_span_once() {
        let rows = flatten_spans(&[span("a", Some("b"), 1), span("b", Some("a"), 2), span("self", Some("self"), 3)]);
        assert_eq!(rows.iter().map(|r| r.span.span_id.as_str()).collect::<Vec<_>>(), ["self"]);
    }

    #[test]
    fn given_hosted_and_local_runs_when_main_is_asked_then_it_is_the_newest_earlier_hosted_run() {
        let current = run("d", 4, "local");
        let recent = [run("e", 5, "ci"), current.clone(), run("c", 3, "local"), run("b", 2, "ci"), run("a", 1, "ci")];
        assert_eq!(main_baseline(&current, &recent).map(|r| r.id.as_str()), Some("b"));
        assert_eq!(main_baseline(&run("a", 1, "ci"), &recent), None);
    }

    #[test]
    fn given_more_points_than_the_limit_when_the_trend_is_built_then_it_keeps_the_newest_oldest_first_and_stops_at_the_run() {
        let points = [point("d", 4, 14.0), point("c", 3, 13.0), point("b", 2, 12.0), point("a", 1, 11.0)];
        let trend = trend_of(&points, &run("c", 3, "ci"), 2);
        let line = &trend["android.frameP95Ms"];
        assert_eq!(line.iter().map(|p| (p.run_id.as_str(), p.sha.as_str(), p.value)).collect::<Vec<_>>(), [("b", "sha-b", 12.0), ("c", "sha-c", 13.0)]);
    }

    #[test]
    fn given_regressions_of_every_verdict_when_summarised_then_each_is_counted() {
        let verdict = |v: &str| Regression { perf_run_id: "b".into(), metric: "m".into(), baseline_perf_run_id: "a".into(), baseline: 1.0, value: 1.0, delta_pct: 0.0, verdict: v.into() };
        let mut report = assemble(&PerfReport { run: run("b", 2, "ci"), frames: None, profile: vec![], resources: None, spans: vec![] }, None, &[], 10.0, 10);
        report.regressions = vec![verdict("regressed"), verdict("regressed"), verdict("improved"), verdict("same")];
        assert_eq!(summarize(&[report]), Summary { regressed: 2, improved: 1, same: 1 });
    }
}
