//! A step's breakdown: the shard runner's units that ran inside it, joined to the step by job and time, and which long steps have none.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::records::CiUnit;
use super::report::{CiReportJob, CiReportRun, CiStepAggregate};

/// A step whose p50 reaches this many seconds needs a breakdown.
pub const LONG_STEP_S: f64 = 120.0;
/// A unit may start a moment before the provider's whole-second step start.
const SLACK_MS: i64 = 5_000;

/// One unit the shard runner ran inside a step: its wall span and how it ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportChild {
    pub name: String,
    pub stage: String,
    /// Epoch milliseconds.
    pub started_ms: i64,
    pub ended_ms: i64,
    /// `ran`, `hit` or `failed`.
    pub outcome: String,
}

/// One child of a step over the window: its median wall seconds and the current period against the previous one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiChildAggregate {
    pub name: String,
    /// Runs in which the step ran the child.
    pub n: i64,
    pub p50: f64,
    pub current_p50: Option<f64>,
    pub previous_p50: Option<f64>,
    pub change_pct: Option<f64>,
}

/// The job without its matrix parameters: `integration-tests` for `integration-tests (2/4)` and for the lane jobs' bare `rust-flow 16/29`.
fn base(job: &str) -> &str {
    let shard = |s: &str| s.split_once('/').is_some_and(|(i, n)| [i, n].iter().all(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())));
    match job.rsplit_once(' ') {
        Some((head, last)) if shard(last) => head,
        _ => job.split(" (").next().unwrap_or(job),
    }
}

/// The jobs a unit row may belong to: the one it names exactly (rows written with `WF_CI_JOB_NAME`), else every job whose name without its shard
/// suffix is the row's job or stage.
fn jobs_of(jobs: &[CiReportJob], unit: &CiUnit) -> Vec<usize> {
    let exact: Vec<usize> = jobs.iter().enumerate().filter(|(_, j)| j.job == unit.job).map(|(i, _)| i).collect();
    if !exact.is_empty() {
        return exact;
    }
    jobs.iter().enumerate().filter(|(_, j)| base(&j.job) == unit.job || base(&j.job) == unit.stage).map(|(i, _)| i).collect()
}

/// Puts each ended unit under the one step whose window holds it. A unit two steps could hold (parallel shards written before rows named their
/// job) is left out: a wrong breakdown is worse than none.
pub fn attach_units(runs: &mut [CiReportRun], units: &[CiUnit]) {
    let mut by_run = BTreeMap::<&str, Vec<&CiUnit>>::new();
    for u in units.iter().filter(|u| u.outcome != "running" && u.started_ms > 0) {
        by_run.entry(u.run_id.as_str()).or_default().push(u);
    }
    for run in runs.iter_mut() {
        let Some(units) = by_run.get(run.run.run_id.as_str()) else { continue };
        for unit in units {
            let Some(ended) = unit.ended_ms.filter(|e| *e >= unit.started_ms) else { continue };
            let holds: Vec<(usize, usize)> = jobs_of(&run.jobs, unit)
                .into_iter()
                .flat_map(|j| run.jobs[j].steps.iter().enumerate().map(move |(s, step)| (j, s, step.started, step.completed)))
                .filter(|(_, _, started, completed)| matches!((started, completed), (Some(a), Some(b)) if a * 1000 - SLACK_MS <= unit.started_ms && ended <= b * 1000 + SLACK_MS))
                .map(|(j, s, _, _)| (j, s))
                .collect();
            if let [(j, s)] = holds[..] {
                run.jobs[j].steps[s].children.get_or_insert_with(Vec::new).push(CiReportChild {
                    name: unit.unit.clone(),
                    stage: unit.stage.clone(),
                    started_ms: unit.started_ms,
                    ended_ms: ended,
                    outcome: unit.outcome.clone(),
                });
            }
        }
        for step in run.jobs.iter_mut().flat_map(|j| j.steps.iter_mut()) {
            if let Some(children) = step.children.as_mut() {
                children.sort_by(|a, b| (a.started_ms, &a.name).cmp(&(b.started_ms, &b.name)));
            }
        }
    }
}

/// The keys of the long steps (p50 at least `LONG_STEP_S`) no run broke down, longest first.
pub fn uncovered(aggregates: &[CiStepAggregate]) -> Vec<String> {
    let mut long: Vec<&CiStepAggregate> = aggregates.iter().filter(|a| a.p50 >= LONG_STEP_S && a.children.as_ref().is_none_or(Vec::is_empty)).collect();
    long.sort_by(|a, b| b.p50.total_cmp(&a.p50).then_with(|| a.key.cmp(&b.key)));
    long.into_iter().map(|a| a.key.clone()).collect()
}
