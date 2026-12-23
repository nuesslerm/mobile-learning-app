//! The shard runner's per-unit rows (`CI_UNIT`): a row when a test unit of a weighted stage starts and its span when it ends, so a long step shows which
//! unit it is in and the series of spans regenerates `data/shard-weights.json` (`wf ci plan shard-weights`). The rows go to the job-local database; the report
//! job's merge sends them to the shared database, and no job holds a database credential.
use crate::infrastructure::nx_ledger::TaskRun;
use std::collections::BTreeMap;
use wf_bucket::ci_db::{self, UnitSpan};
use wf_bucket::ci_metrics::Gauges;

#[derive(Clone, Copy)]
pub(crate) struct RunScope<'a> {
    label: &'a str,
    pub lane: &'a super::ci_lanes::Lane,
}

impl<'a> RunScope<'a> {
    #[cfg(test)]
    pub fn named(name: &str, tags: &[&str]) -> RunScope<'static> {
        let lane: &'static super::ci_lanes::Lane = Box::leak(Box::new(super::ci_lanes::Lane::from_tags(tags.iter().copied()).expect("tags name a lane")));
        RunScope { label: Box::leak(name.to_string().into_boxed_str()), lane }
    }

    pub fn lane(name: &'a str, definition: &'a super::ci_lanes::Lane) -> Self {
        Self { label: name, lane: definition }
    }

    pub fn label_key(self) -> &'static str {
        "lane"
    }

    pub fn label(self) -> &'a str {
        self.label
    }

    pub fn weighted(self) -> bool {
        super::ci_nx_layout::runtime(self.lane)
    }

    pub fn unit_of(self, task: &str) -> Option<String> {
        super::shard_weights::unit_of(self.lane.kind(), task)
    }
}

/// A unit shorter than this is not a gauge: the series would be many and say nothing.
const GAUGE_MIN_S: f64 = 2.0;

fn var(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

/// The job a stage's rows belong to: a `core-tests` job runs two stages, so the stage names it (as `CI_TASK.JOB` does).
pub(crate) fn job_of(stage: &str) -> String {
    var("GITHUB_JOB").map(|j| if j == "core-tests" { stage.to_string() } else { j }).unwrap_or_default()
}

/// The job a unit row names: the job's display name when the workflow sets `WF_CI_JOB_NAME` (`integration-tests (3/4)`), so the report joins the
/// row to that shard's step; else `job_of`.
pub(crate) fn row_job_of(stage: &str) -> String {
    var("WF_CI_JOB_NAME").unwrap_or_else(|| job_of(stage))
}

/// A row per project the stage's Nx run is about to run, `running` until the run ends.
pub(crate) fn started(scope: RunScope<'_>, target: &str, projects: &[String]) {
    let Some(run) = var("GITHUB_RUN_ID").filter(|_| scope.weighted()) else { return };
    let stage = scope.label();
    let (job, now) = (row_job_of(stage), wf_kit::time::now_ms() as i64);
    let first = target.split(',').next().unwrap_or_default();
    let spans: Vec<UnitSpan> = projects
        .iter()
        .filter_map(|p| scope.unit_of(&format!("{p}:{first}")))
        .map(|unit| UnitSpan { run: run.clone(), job: job.clone(), stage: stage.to_string(), unit, started_ms: now, ended_ms: None, ms: None, outcome: "running".to_string() })
        .collect();
    if let Err(why) = ci_db::record_units_local(&spans) {
        wf_kit::wf_err!("wf: ci units not recorded: {why}");
    }
}

/// The spans of the units the tasks of one Nx run belong to: the first start to the last end, the milliseconds of the tasks that ran, `ran` when any did,
/// `failed` when any failed and `hit` when all were replayed.
pub(crate) fn spans(run: &str, scope: RunScope<'_>, tasks: &[TaskRun]) -> Vec<UnitSpan> {
    if !scope.weighted() {
        return Vec::new();
    }
    let stage = scope.label();
    let job = row_job_of(stage);
    let mut by_unit: BTreeMap<String, Vec<&TaskRun>> = BTreeMap::new();
    for t in tasks {
        if let Some(unit) = scope.unit_of(&t.task) {
            by_unit.entry(unit).or_default().push(t);
        }
    }
    by_unit
        .into_iter()
        .map(|(unit, ts)| {
            let ran = ts.iter().any(|t| t.outcome == "ran");
            let started = ts.iter().map(|t| t.started_ms).filter(|m| *m > 0).min().unwrap_or(0);
            let ended = ts.iter().map(|t| t.ended_ms).max().filter(|m| *m > 0);
            let outcome = if ts.iter().any(|t| !t.passed) { "failed" } else if ran { "ran" } else { "hit" };
            UnitSpan { run: run.to_string(), job: job.clone(), stage: stage.to_string(), unit, started_ms: started, ended_ms: ended, ms: Some(ts.iter().filter(|t| t.outcome == "ran").map(|t| t.ms).sum()), outcome: outcome.to_string() }
        })
        .collect()
}

pub(crate) fn record(spans: &[UnitSpan]) {
    if spans.is_empty() {
        return;
    }
    if let Err(why) = ci_db::record_units_local(spans) {
        wf_kit::wf_err!("wf: ci units not recorded: {why}");
    }
}

/// One iOS case as a unit of `ios-e2e-tests`: the Nx task is a whole journey book of half an hour, so the step's breakdown is its cases.
pub(crate) fn ios_case(case: &str, started_ms: i64, ended_ms: i64, verdict: &str) {
    const STAGE: &str = "ios-e2e-tests";
    let Some(run) = var("GITHUB_RUN_ID") else { return };
    let outcome = if verdict == "pass" { "ran" } else { "failed" };
    let span = UnitSpan { run, job: row_job_of(STAGE), stage: STAGE.to_string(), unit: case.to_string(), started_ms, ended_ms: Some(ended_ms), ms: Some(ended_ms - started_ms), outcome: outcome.to_string() };
    record(&[span]);
}

/// `ci.unit.duration_s{stage,unit}` of each unit that ran for 2 s or more.
pub(crate) fn gauges(into: &mut Gauges, spans: &[UnitSpan]) {
    for u in spans.iter().filter(|u| u.outcome != "hit") {
        let seconds = u.ms.unwrap_or(0) as f64 / 1000.0;
        if seconds >= GAUGE_MIN_S {
            into.set("ci.unit.duration_s", &u.stage, &u.unit, seconds);
        }
    }
}

/// The run ended: whatever it left `running` is dropped.
pub(crate) fn clear_running(scope: RunScope<'_>) {
    let stage = scope.label();
    if let (Some(run), true) = (var("GITHUB_RUN_ID"), scope.weighted()) {
        if let Err(why) = ci_db::clear_running_units(&run, &row_job_of(stage), stage) {
            wf_kit::wf_err!("wf: ci units not cleared: {why}");
        }
    }
}
