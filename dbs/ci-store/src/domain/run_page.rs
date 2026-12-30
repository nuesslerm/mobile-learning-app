//! One run as the dashboard draws it: why each target ran, where the time of each job went, and what the caches answered. Times are seconds after the run started.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::metrics::CiMetric;
use super::plan::{CiPlanRows, CiPlanTarget};
use super::records::{CiJob, CiRun, CiSample, CiStep, CiTask};

pub const SCHEMA: i64 = 1;

/// The runs that have a page, newest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunIndex {
    pub schema: i64,
    pub generated_at: i64,
    pub runs: Vec<CiRunHead>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunHead {
    pub run_id: String,
    pub sha: String,
    /// The first line of the commit's message; empty when it could not be found.
    pub title: String,
    /// Epoch seconds.
    pub started_at: i64,
    pub wall_s: f64,
    pub runner_s: f64,
    pub conclusion: String,
    pub jobs: i64,
    pub failed_jobs: Vec<String>,
    pub targets: CiRunCounts,
}

/// How a run's targets ended. A run planned before plans were kept does not know how many were saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunCounts {
    pub ran: i64,
    pub replayed: i64,
    pub failed: i64,
    /// Had an earlier pass with the same inputs, so no job was started for them.
    pub saved: Option<i64>,
    /// Needs a machine no job has.
    pub elsewhere: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunPage {
    pub schema: i64,
    pub generated_at: i64,
    pub run: CiRunHead,
    /// The run before it that has a page.
    pub previous: Option<CiRunHead>,
    /// The settings it was planned with; `null` for a run planned before plans were kept.
    pub plan: Option<CiRunPlan>,
    /// The jobs that decided when the run finished, first to last.
    pub chain: Vec<String>,
    pub levels: CiRunLevels,
    /// By the moment each could start.
    pub jobs: Vec<CiRunJob>,
    pub caches: Vec<CiRunCache>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunPlan {
    pub work_s: i64,
    pub at_once: i64,
    pub unmeasured_s: i64,
    pub cache_off: Option<String>,
}

/// Where a machine counts as idle and as saturated, and how far apart its readings are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunLevels {
    pub idle_cpu_pct: f64,
    pub saturated_cpu_pct: f64,
    pub saturated_psi_pct: f64,
    pub sample_s: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum CiPhase {
    /// Until the jobs or the build it needs are done.
    Waiting,
    /// Until a machine is free.
    Queue,
    Setup,
    Build,
    Tests,
    Upload,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunJob {
    pub job: String,
    pub job_group: String,
    pub conclusion: String,
    pub from_s: f64,
    pub to_s: f64,
    /// Its steps, with the waiting and the queue before the first; they touch, in order.
    pub steps: Vec<CiRunStep>,
    pub targets: Vec<CiRunTarget>,
    pub cores: Option<i64>,
    pub mem_total_mb: Option<f64>,
    /// `null` when the machine kept no readings.
    pub readings: Option<CiRunReadings>,
    /// `null` for a job that did not fail.
    pub failure: Option<CiRunFailure>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunFailure {
    pub step: String,
    /// The lines of the job's log that say why; empty when none could be told.
    pub excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunStep {
    pub name: String,
    pub phase: CiPhase,
    pub from_s: f64,
    pub to_s: f64,
    pub conclusion: Option<String>,
    pub idle_s: Option<f64>,
}

/// A target of a job. One the plan gave to the job that left no row has no times and the outcome `missing`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunTarget {
    pub target: String,
    pub hash: String,
    /// `ran`, `replayed`, `failed` or `missing`.
    pub outcome: String,
    pub from_s: Option<f64>,
    pub to_s: Option<f64>,
    pub cpu_s: Option<f64>,
    /// Why it was planned; `null` when the run has no plan of it.
    pub reason: Option<CiRunReason>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunReason {
    pub why: String,
    pub changed: Vec<String>,
    pub changed_count: i64,
    pub expected_s: Option<i64>,
    pub measured: bool,
}

/// A machine's readings as columns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunReadings {
    pub at_s: Vec<f64>,
    pub cpu: Vec<f64>,
    pub mem_mb: Vec<f64>,
    pub psi_cpu: Vec<Option<f64>>,
}

/// What one cache answered over the run's jobs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiRunCache {
    /// `targets`, `compiler` or `compiler store`.
    pub cache: String,
    pub hits: i64,
    pub misses: i64,
    pub writes: i64,
    /// Requests it refused, gave up on or skipped.
    pub refused: i64,
}

/// The rows one page is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunRows {
    pub run_id: String,
    pub run: Option<CiRun>,
    pub plan: Option<CiPlanRows>,
    pub jobs: Vec<CiJob>,
    pub steps: Vec<CiStep>,
    pub tasks: Vec<CiTask>,
    pub samples: Vec<CiSample>,
    pub metrics: Vec<CiMetric>,
}

/// The workflow steps that run tests and that build; every other step is setup or upload.
pub const TESTS: [&str; 2] = ["Run the targets of this job", "Run the e2e tests"];
pub const BUILDS: [&str; 5] =
    ["This commit's wf", "Export the web app", "Publish the EAS Update the Android e2e tests load", "rca-service and rca-exec, from the Nx cache", "The backends on this runner"];
const WAITS: &str = "/await-artifact";
/// (the scope of the readings, the name the page gives the cache).
const CACHES: [(&str, &str); 3] = [("nx", "targets"), ("sccache-compiler", "compiler"), ("sccache", "compiler store")];

/// The phase of each step: what comes before the job's last build or test is its setup, what comes after is its upload.
fn phases(steps: &[&CiStep]) -> Vec<CiPhase> {
    let work = |step: &CiStep| match step.step.as_deref().unwrap_or_default() {
        name if TESTS.contains(&name) => Some(CiPhase::Tests),
        name if BUILDS.contains(&name) => Some(CiPhase::Build),
        name if name.contains(WAITS) => Some(CiPhase::Waiting),
        _ => None,
    };
    let last_work = steps.iter().rposition(|step| matches!(work(step), Some(CiPhase::Tests | CiPhase::Build)));
    steps.iter().enumerate().map(|(at, step)| work(step).unwrap_or(if last_work.is_some_and(|last| at > last) { CiPhase::Upload } else { CiPhase::Setup })).collect()
}

/// `tests` for `tests 3/12`; a job without a place is its own group.
fn group(job: &str) -> &str {
    let place = |s: &str| s.split_once('/').is_some_and(|(n, of)| [n, of].iter().all(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())));
    job.rsplit_once(' ').filter(|(_, last)| place(last)).map_or(job, |(group, _)| group)
}

/// When a job could start: what it waited for was done and it began to wait for a machine.
fn ready(job: &CiJob) -> Option<i64> {
    Some(job.started? - job.queued_s.unwrap_or(0))
}

struct Clock(i64);

impl Clock {
    fn at(&self, seconds: i64) -> f64 {
        (seconds - self.0) as f64
    }

    fn at_ms(&self, ms: i64) -> f64 {
        (ms - self.0 * 1000) as f64 / 1000.0
    }
}

fn steps_of(job: &CiJob, started: i64, rows: &RunRows, clock: &Clock) -> Vec<CiRunStep> {
    let before = |name: &str, phase, from: i64, to: i64| (to > from).then(|| CiRunStep { name: name.into(), phase, from_s: clock.at(from), to_s: clock.at(to), conclusion: None, idle_s: None });
    let ready = started - job.queued_s.unwrap_or(0);
    let mut own: Vec<&CiStep> = rows.steps.iter().filter(|s| s.job == job.job && s.conclusion.as_deref() != Some("skipped") && s.started.is_some() && s.completed.is_some()).collect();
    own.sort_by_key(|s| s.step_no);
    let phases = phases(&own);
    let ran = own.iter().zip(phases).map(|(s, phase)| CiRunStep {
        name: s.step.clone().unwrap_or_default(),
        phase,
        from_s: clock.at(s.started.unwrap_or(started)),
        to_s: clock.at(s.completed.unwrap_or(started)),
        conclusion: s.conclusion.clone(),
        idle_s: s.idle_s,
    });
    before("Waiting for the jobs it needs", CiPhase::Waiting, clock.0, ready).into_iter().chain(before("Waiting for a machine", CiPhase::Queue, ready, started)).chain(ran).collect()
}

fn reason(target: &CiPlanTarget) -> CiRunReason {
    CiRunReason { why: target.why.clone(), changed: target.changed.clone(), changed_count: target.changed_count, expected_s: target.seconds, measured: target.measured }
}

fn outcome(task: &CiTask) -> &'static str {
    match (task.passed, task.outcome.as_str()) {
        (0, _) => "failed",
        (_, "hit") => "replayed",
        _ => "ran",
    }
}

fn targets_of(job: &str, rows: &RunRows, clock: &Clock) -> Vec<CiRunTarget> {
    let planned: BTreeMap<&str, &CiPlanTarget> = rows.plan.iter().flat_map(|p| &p.targets).filter(|t| t.decision == "run").map(|t| (t.target.as_str(), t)).collect();
    let mut out: Vec<CiRunTarget> = rows
        .tasks
        .iter()
        .filter(|t| t.shard.as_deref() == Some(job))
        .map(|t| CiRunTarget {
            target: t.task.clone(),
            hash: t.hash.clone(),
            outcome: outcome(t).into(),
            from_s: t.started_ms.map(|ms| clock.at_ms(ms)),
            to_s: t.ended_ms.map(|ms| clock.at_ms(ms)),
            cpu_s: t.cpu_s,
            reason: planned.get(t.task.as_str()).map(|p| reason(p)),
        })
        .collect();
    let left_no_row = planned.values().filter(|p| p.job.as_deref() == Some(job) && !out.iter().any(|t| t.target == p.target));
    let missing: Vec<CiRunTarget> =
        left_no_row.map(|p| CiRunTarget { target: p.target.clone(), hash: p.hash.clone(), outcome: "missing".into(), from_s: None, to_s: None, cpu_s: None, reason: Some(reason(p)) }).collect();
    out.sort_by(|a, b| a.from_s.unwrap_or(f64::MAX).total_cmp(&b.from_s.unwrap_or(f64::MAX)).then_with(|| a.target.cmp(&b.target)));
    out.extend(missing);
    out
}

fn readings_of(job: &str, rows: &RunRows, clock: &Clock) -> Option<CiRunReadings> {
    let own: Vec<&CiSample> = rows.samples.iter().filter(|s| s.job == job).collect();
    (!own.is_empty()).then(|| CiRunReadings {
        at_s: own.iter().map(|s| clock.at(s.t)).collect(),
        cpu: own.iter().map(|s| s.cpu).collect(),
        mem_mb: own.iter().map(|s| s.mem_used_mb).collect(),
        psi_cpu: own.iter().map(|s| s.psi_cpu).collect(),
    })
}

fn failure_of(job: &CiJob) -> Option<CiRunFailure> {
    failed(job.conclusion.as_deref().unwrap_or_default()).then(|| CiRunFailure { step: job.step.clone().unwrap_or_default(), excerpt: job.excerpt.clone().unwrap_or_default() })
}

fn failed(conclusion: &str) -> bool {
    matches!(conclusion, "failure" | "timed_out")
}

fn caches_of(metrics: &[CiMetric]) -> Vec<CiRunCache> {
    CACHES
        .iter()
        .filter_map(|(scope, cache)| {
            let own: Vec<&CiMetric> = metrics.iter().filter(|m| m.metric == "ci.cache.requests" && m.scope == *scope).collect();
            let sum = |names: &[&str]| own.iter().filter(|m| names.contains(&m.name.as_str())).map(|m| m.value).sum::<f64>() as i64;
            (!own.is_empty()).then(|| CiRunCache {
                cache: (*cache).into(),
                hits: sum(&["hit"]),
                misses: sum(&["miss"]),
                writes: sum(&["put"]),
                refused: sum(&["dropped-put", "quota-exceeded", "skipped", "error", "write-error"]),
            })
        })
        .collect()
}

fn conclusion_of(jobs: &[&CiJob]) -> &'static str {
    let any = |ends: &[&str]| jobs.iter().any(|j| j.conclusion.as_deref().is_some_and(|c| ends.contains(&c)));
    if jobs.iter().any(|j| j.conclusion.as_deref().is_some_and(failed)) {
        "failure"
    } else if any(&["cancelled"]) {
        "cancelled"
    } else {
        "success"
    }
}

fn counts_of(rows: &RunRows) -> CiRunCounts {
    let ended = |want: &str| rows.tasks.iter().filter(|t| outcome(t) == want).count() as i64;
    let decided = |want: &str| rows.plan.as_ref().map(|p| p.targets.iter().filter(|t| t.decision == want).count() as i64);
    CiRunCounts { ran: ended("ran"), replayed: ended("replayed"), failed: ended("failed"), saved: decided("saved"), elsewhere: decided("elsewhere") }
}

/// Cancelled while it still waited: GitHub gives it a start and an end, but no machine worked on it.
fn never_started(job: &CiRunJob) -> bool {
    job.conclusion == "cancelled" && job.steps.iter().all(|s| matches!(s.phase, CiPhase::Waiting | CiPhase::Queue))
}

/// The page of one run; `None` when no job of it finished.
pub fn page(rows: &RunRows, title: String, levels: CiRunLevels, generated_at: i64) -> Option<CiRunPage> {
    let ran: Vec<&CiJob> = rows.jobs.iter().filter(|j| j.started.is_some_and(|s| s > 0) && j.conclusion.as_deref().is_some_and(|c| c != "skipped")).collect();
    let clock = Clock(ran.iter().filter_map(|j| ready(j)).min()?);
    let mut jobs: Vec<CiRunJob> = ran
        .iter()
        .filter_map(|j| {
            let started = j.started?;
            Some(CiRunJob {
                job: j.job.clone(),
                job_group: group(&j.job).into(),
                conclusion: j.conclusion.clone().unwrap_or_default(),
                from_s: clock.at(started),
                to_s: clock.at(started + j.secs),
                steps: steps_of(j, started, rows, &clock),
                targets: targets_of(&j.job, rows, &clock),
                cores: j.cores,
                mem_total_mb: j.mem_total_mb,
                readings: readings_of(&j.job, rows, &clock),
                failure: failure_of(j),
            })
        })
        .collect();
    jobs.sort_by(|a, b| a.from_s.total_cmp(&b.from_s).then_with(|| a.job.cmp(&b.job)));
    let run = CiRunHead {
        run_id: rows.run_id.clone(),
        sha: ran.iter().map(|j| j.sha.clone()).find(|sha| !sha.is_empty()).unwrap_or_default(),
        title,
        started_at: clock.0,
        wall_s: jobs.iter().map(|j| j.to_s).fold(0.0, f64::max),
        runner_s: jobs.iter().filter(|j| !never_started(j)).map(|j| j.to_s - j.from_s).sum(),
        conclusion: conclusion_of(&ran).into(),
        jobs: jobs.len() as i64,
        failed_jobs: jobs.iter().filter(|j| failed(&j.conclusion)).map(|j| j.job.clone()).collect(),
        targets: counts_of(rows),
    };
    let chain = rows.run.as_ref().and_then(|r| r.critical_path_job.as_deref()).unwrap_or_default();
    Some(CiRunPage {
        schema: SCHEMA,
        generated_at,
        run,
        previous: None,
        plan: rows.plan.as_ref().map(|p| CiRunPlan { work_s: p.plan.work_s, at_once: p.plan.at_once, unmeasured_s: p.plan.unmeasured_s, cache_off: p.plan.cache_off.clone() }),
        chain: chain.split(" > ").filter(|job| !job.is_empty()).map(String::from).collect(),
        levels,
        jobs,
        caches: caches_of(&rows.metrics),
    })
}

/// Sorts the pages newest first, gives each the run before it, and lists them.
pub fn index(pages: &mut [CiRunPage], generated_at: i64) -> CiRunIndex {
    pages.sort_by(|a, b| (b.run.started_at, &b.run.run_id).cmp(&(a.run.started_at, &a.run.run_id)));
    let runs: Vec<CiRunHead> = pages.iter().map(|p| p.run.clone()).collect();
    for (page, before) in pages.iter_mut().zip(runs.iter().skip(1)) {
        page.previous = Some(before.clone());
    }
    CiRunIndex { schema: SCHEMA, generated_at, runs }
}
