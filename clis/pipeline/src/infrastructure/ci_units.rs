//! The rows one CI job writes about the targets it runs (`CI_UNIT`): a row when a target starts and its span when it ends, so a long step shows
//! which target it is in. The rows go to the job-local database; the report job's merge sends them to the shared database, and no job holds a
//! database credential.
use crate::infrastructure::target_ledger::TaskRun;
use std::collections::{BTreeMap, BTreeSet};
use wf_bucket::ci_db::{self, UnitSpan};
use wf_bucket::ci_metrics::Gauges;

/// The suite of a target that is no test: a build another target needs.
pub(crate) const BUILD: &str = "build";
/// The suite of a browser or device test.
pub(crate) const E2E: &str = "e2e";

/// What the rows of a job are filed under.
#[derive(Clone, Debug)]
pub(crate) struct JobRows {
    pub run: String,
    /// The job's name as GitHub shows it, which joins a row to that job's step.
    pub job: String,
    suites: BTreeMap<String, String>,
}

impl JobRows {
    pub fn new(run: &str, job: &str, suites: impl IntoIterator<Item = (String, String)>) -> JobRows {
        JobRows { run: run.to_string(), job: job.to_string(), suites: suites.into_iter().collect() }
    }

    /// None outside a CI run: nothing reads the rows of a run by hand.
    pub fn of_this_job(suites: impl IntoIterator<Item = (String, String)>) -> Option<JobRows> {
        Some(JobRows::new(&var("GITHUB_RUN_ID")?, &job_name(), suites))
    }

    pub fn suite_of(&self, target: &str) -> &str {
        self.suites.get(target).map_or(BUILD, String::as_str)
    }
}

/// A target shorter than this is not a gauge: the series would be many and say nothing.
const GAUGE_MIN_S: f64 = 2.0;

fn var(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

/// The job's name as GitHub shows it when the workflow sets `WF_CI_JOB_NAME` (`tests 3/36`), else its key in the workflow.
pub(crate) fn job_name() -> String {
    var("WF_CI_JOB_NAME").or_else(|| var("GITHUB_JOB")).unwrap_or_default()
}

fn record(spans: &[UnitSpan]) {
    if spans.is_empty() {
        return;
    }
    if let Err(why) = ci_db::record_units_local(spans) {
        wf_kit::wf_err!("wf: ci units not recorded: {why}");
    }
}

fn span(rows: &JobRows, target: &str, started_ms: i64, outcome: &str) -> UnitSpan {
    UnitSpan { run: rows.run.clone(), job: rows.job.clone(), stage: rows.suite_of(target).to_string(), unit: target.to_string(), started_ms, ended_ms: None, ms: None, outcome: outcome.to_string() }
}

/// The target prints its first line now: `running` until `ended`.
pub(crate) fn started(rows: &JobRows, target: &str, now_ms: i64) {
    record(&[span(rows, target, now_ms, "running")]);
}

pub(crate) fn spans(rows: &JobRows, tasks: &[TaskRun]) -> Vec<UnitSpan> {
    tasks
        .iter()
        .map(|t| {
            let ran = t.outcome == "ran";
            let outcome = if !t.passed { "failed" } else if ran { "ran" } else { "hit" };
            UnitSpan { ended_ms: Some(t.ended_ms).filter(|ms| *ms > 0), ms: Some(if ran { t.ms } else { 0 }), ..span(rows, &t.task, t.started_ms, outcome) }
        })
        .collect()
}

/// The run ended: every target's span is written and whatever is still `running` is dropped.
pub(crate) fn ended(rows: &JobRows, spans: &[UnitSpan]) {
    record(spans);
    let suites: BTreeSet<&str> = rows.suites.values().map(String::as_str).chain([BUILD]).collect();
    for suite in suites {
        if let Err(why) = ci_db::clear_running_units(&rows.run, &rows.job, suite) {
            wf_kit::wf_err!("wf: ci units not cleared: {why}");
        }
    }
}

/// One iOS case as a unit of its own: the target is a whole journey book of half an hour, so the step's breakdown is its cases.
pub(crate) fn ios_case(case: &str, started_ms: i64, ended_ms: i64, verdict: &str) {
    let Some(rows) = JobRows::of_this_job([(case.to_string(), E2E.to_string())]) else { return };
    let outcome = if verdict == "pass" { "ran" } else { "failed" };
    record(&[UnitSpan { ended_ms: Some(ended_ms), ms: Some(ended_ms - started_ms), ..span(&rows, case, started_ms, outcome) }]);
}

/// `ci.unit.duration_s{stage,unit}` of each target that ran for 2 s or more.
pub(crate) fn gauges(into: &mut Gauges, spans: &[UnitSpan]) {
    for u in spans.iter().filter(|u| u.outcome != "hit") {
        let seconds = u.ms.unwrap_or(0) as f64 / 1000.0;
        if seconds >= GAUGE_MIN_S {
            into.set("ci.unit.duration_s", &u.stage, &u.unit, seconds);
        }
    }
}
