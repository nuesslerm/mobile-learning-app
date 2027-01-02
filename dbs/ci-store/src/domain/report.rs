//! The records of the `wf ci db report` document and the per-step aggregate over its window, as plain data.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::breakdown::{CiChildAggregate, CiReportChild};
use super::compiler_report::CiCompilerPoint;
use super::records::{CiJobHitRate, CiRun};
use super::tests_report::CiTestsReport;
use super::traces::CiTracesReport;

/// Points of a step's trend, the newest kept.
pub const TREND_POINTS: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportJob {
    pub job: String,
    pub secs: i64,
    /// `skipped` jobs and the sampler placeholders (`ts` 0) are kept so the dashboard can count what it hides.
    pub conclusion: Option<String>,
    pub ts: i64,
    /// Every step of the job by step number.
    pub steps: Vec<CiReportStep>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportCommand {
    pub command: String,
    pub category: String,
    pub duration_ms: i64,
    pub outcome: Option<String>,
}

/// One step of a job as the provider reported it, with the sampler's idle and saturated seconds when it ran under the sampler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportStep {
    pub step_no: i64,
    pub name: String,
    /// Epoch seconds.
    pub started: Option<i64>,
    pub completed: Option<i64>,
    pub duration_s: Option<f64>,
    pub conclusion: Option<String>,
    pub idle_s: Option<f64>,
    pub saturated_s: Option<f64>,
    /// Empty when the run recorded none for the step, or when the run is older than the runs that keep commands (`CiReportRun.commandsKept`).
    pub commands: Vec<CiReportCommand>,
    /// The units the shard runner ran inside the step, by start; absent when none could be joined to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub children: Option<Vec<CiReportChild>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportRun {
    pub run: CiRun,
    pub sha: String,
    /// Epoch seconds of the run's newest job; 0 when no job row has a stamp.
    pub ts: i64,
    pub jobs: Vec<CiReportJob>,
    /// False when the document dropped this run's commands to stay small.
    pub commands_kept: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiStepPoint {
    pub run_id: String,
    pub secs: f64,
}

/// One step name of one job over the window: its spread, the current period against the previous one, and its seconds per run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiStepAggregate {
    /// `job / step`.
    pub key: String,
    pub job: String,
    pub step: String,
    /// Runs that ran the step.
    pub n: i64,
    pub p50: f64,
    pub p95: f64,
    pub current_p50: Option<f64>,
    pub previous_p50: Option<f64>,
    /// `(current - previous) / previous * 100`; null when a period has no sample or the previous median is 0.
    pub change_pct: Option<f64>,
    /// Seconds per run, oldest first, the newest `TREND_POINTS` kept.
    pub trend: Vec<CiStepPoint>,
    /// The step's units over the window by p50, longest first; absent when no run broke the step down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub children: Option<Vec<CiChildAggregate>>,
}

/// The current period is the newest half of the stamped runs of the window (the larger half when the count is odd); the previous period is the rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportPeriod {
    pub current_runs: i64,
    pub previous_runs: i64,
    /// Stamp of the oldest run in the current period; 0 when the window has no stamped run.
    pub current_from: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportDocument {
    pub schema: i64,
    pub generated_at: i64,
    pub source: String,
    pub runs: Vec<CiReportRun>,
    pub period: CiReportPeriod,
    /// Sorted by p95, longest first.
    pub step_aggregates: Vec<CiStepAggregate>,
    pub job_hit_rates: Vec<CiJobHitRate>,
    /// The p50 from which a step needs a breakdown, and the keys of those that have none, longest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub long_step_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub uncovered: Option<Vec<String>>,
    /// Flow, integration and e2e tests of the newest runs; absent from a document made before tests were reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tests: Option<CiTestsReport>,
    /// What the Tamagui compiler left in each recent run's iOS bundle; absent from a document made before it was reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub compiler: Option<Vec<CiCompilerPoint>>,
    /// Use cases and screens of the newest runs that kept traces; absent when none did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub traces: Option<CiTracesReport>,
}

/// Nearest-rank percentile of sorted values: the smallest value with at least `q` of the values at or below it.
pub fn percentile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (q * sorted.len() as f64).ceil() as usize;
    Some(sorted[rank.clamp(1, sorted.len()) - 1])
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    percentile(&values, 0.5)
}

/// The current and previous medians of `(run index, seconds)` samples and the change between them.
fn periods(samples: &[(usize, f64)], current: usize) -> (Option<f64>, Option<f64>, Option<f64>) {
    let current_p50 = median(samples.iter().filter(|s| s.0 < current).map(|s| s.1).collect());
    let previous_p50 = median(samples.iter().filter(|s| s.0 >= current).map(|s| s.1).collect());
    let change_pct = match (current_p50, previous_p50) {
        (Some(c), Some(p)) if p > 0.0 => Some((c - p) / p * 100.0),
        _ => None,
    };
    (current_p50, previous_p50, change_pct)
}

fn child_aggregates(by_name: BTreeMap<String, Vec<(usize, f64)>>, current: usize) -> Vec<CiChildAggregate> {
    let mut out: Vec<CiChildAggregate> = by_name
        .into_iter()
        .map(|(name, samples)| {
            let (current_p50, previous_p50, change_pct) = periods(&samples, current);
            CiChildAggregate { name, n: samples.len() as i64, p50: median(samples.iter().map(|s| s.1).collect()).unwrap_or(0.0), current_p50, previous_p50, change_pct }
        })
        .collect();
    out.sort_by(|a, b| b.p50.total_cmp(&a.p50).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Splits stamped runs (newest first) into the current and previous period.
pub fn period(runs: &[CiReportRun]) -> CiReportPeriod {
    let stamped: Vec<&CiReportRun> = runs.iter().filter(|r| r.ts > 0).collect();
    let current = stamped.len().div_ceil(2);
    CiReportPeriod { current_runs: current as i64, previous_runs: (stamped.len() - current) as i64, current_from: current.checked_sub(1).map_or(0, |i| stamped[i].ts) }
}

/// The per-step aggregate of runs given newest first. A run without a stamp, a job that is skipped or a placeholder (`ts` 0), a skipped step and a step without a duration give no sample; a step name that occurs twice in a job sums within the run.
pub fn step_aggregates(runs: &[CiReportRun]) -> Vec<CiStepAggregate> {
    let stamped: Vec<&CiReportRun> = runs.iter().filter(|r| r.ts > 0).collect();
    let current = period(runs).current_runs as usize;
    let mut by_key = BTreeMap::<(String, String), Vec<(usize, f64)>>::new();
    let mut child_samples = BTreeMap::<(String, String), BTreeMap<String, Vec<(usize, f64)>>>::new();
    for (index, run) in stamped.iter().enumerate() {
        let mut sums = BTreeMap::<(String, String), f64>::new();
        let mut child_sums = BTreeMap::<(String, String), BTreeMap<String, f64>>::new();
        for job in run.jobs.iter().filter(|j| j.ts != 0 && j.conclusion.as_deref() != Some("skipped")) {
            for step in &job.steps {
                let Some(secs) = step.duration_s.filter(|_| step.conclusion.as_deref() != Some("skipped")) else { continue };
                let key = (job.job.clone(), step.name.clone());
                for child in step.children.iter().flatten() {
                    *child_sums.entry(key.clone()).or_default().entry(child.name.clone()).or_default() += (child.ended_ms - child.started_ms) as f64 / 1000.0;
                }
                *sums.entry(key).or_default() += secs;
            }
        }
        for (key, secs) in sums {
            by_key.entry(key).or_default().push((index, secs));
        }
        for (key, children) in child_sums {
            let into = child_samples.entry(key).or_default();
            for (name, secs) in children {
                into.entry(name).or_default().push((index, secs));
            }
        }
    }
    let mut out: Vec<CiStepAggregate> = by_key
        .into_iter()
        .map(|((job, step), samples)| {
            let mut sorted: Vec<f64> = samples.iter().map(|s| s.1).collect();
            sorted.sort_by(f64::total_cmp);
            let (current_p50, previous_p50, change_pct) = periods(&samples, current);
            let children = child_samples.remove(&(job.clone(), step.clone())).map(|by_name| child_aggregates(by_name, current));
            let trend = samples.iter().take(TREND_POINTS).rev().map(|&(i, secs)| CiStepPoint { run_id: stamped[i].run.run_id.clone(), secs }).collect();
            CiStepAggregate {
                key: format!("{job} / {step}"),
                n: samples.len() as i64,
                p50: percentile(&sorted, 0.5).unwrap_or(0.0),
                p95: percentile(&sorted, 0.95).unwrap_or(0.0),
                current_p50,
                previous_p50,
                change_pct,
                trend,
                children,
                job,
                step,
            }
        })
        .collect();
    out.sort_by(|a, b| b.p95.total_cmp(&a.p95).then_with(|| a.key.cmp(&b.key)));
    out
}
