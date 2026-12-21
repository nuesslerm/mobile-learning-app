//! The documents the CI Observatory's Runners page reads (`ci/runners/index.json`, schema `ci-runners-index/1`, and `ci/runners/<run>.json`, `ci-runners/1`;
//! the parser is `frontend/ci-dashboard/src/core/runners.ts`): one run's jobs, steps, units, Nx tasks and sampler readings turned into runners with their
//! phases and the run's budgets against the run exported before it. Pure: the adapter reads the rows through `RunnerReport` and writes the files.
use super::job_name;
use ci_store::application::ports_runners::RunnerRows;
use ci_store::domain::records::{CiJob, CiSample, CiStep, CiTask, CiUnit};
use serde::Serialize;
use std::collections::BTreeMap;

pub const INDEX_SCHEMA: &str = "ci-runners-index/1";
pub const RUN_SCHEMA: &str = "ci-runners/1";

const WALL_S: f64 = 900.0;
const QUEUE_S: f64 = 120.0;
const SETUP_SHARE_PCT: f64 = 25.0;
const IDLE_SHARE_PCT: f64 = 20.0;
const TEST_CPU_PCT: f64 = 60.0;
const MEM_PEAK_MB: f64 = 12_000.0;

/// How a sampler reading is judged: the levels `wf ci resources` stored the idle and saturated seconds with, and the sampler's interval.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thresholds {
    pub idle_cpu_pct: f64,
    pub saturated_cpu_pct: f64,
    pub saturated_psi_pct: f64,
    pub sample_s: i64,
}

/// The seconds a lane's slowest shard should stay under, and the most it may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneLimit {
    pub target_s: i64,
    pub ceiling_s: i64,
}

/// One run as read from the store, with the subject of its commit.
pub struct RunRows {
    pub run_id: String,
    pub title: String,
    pub rows: RunnerRows,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Queue,
    Setup,
    Install,
    Tests,
    Post,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Unit {
    #[serde(rename = "s")]
    Seconds,
    #[serde(rename = "%")]
    Percent,
    #[serde(rename = "MB")]
    Megabytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Better {
    Lower,
    Higher,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Within,
    Over,
    NoData,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    pub ok: bool,
    pub schema: &'static str,
    pub generated_at: i64,
    pub runs: Vec<RunSummary>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub run_id: String,
    pub sha: String,
    pub title: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub wall_s: Option<f64>,
    pub conclusion: Option<String>,
    pub runner_s: i64,
    pub runners: usize,
    pub budgets_over: usize,
    pub budgets_total: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunDocument {
    pub ok: bool,
    pub schema: &'static str,
    pub generated_at: i64,
    pub run: RunTotals,
    pub thresholds: Thresholds,
    pub budgets: Vec<Budget>,
    pub lanes: Vec<LaneStat>,
    pub runners: Vec<Runner>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunTotals {
    pub run_id: String,
    pub sha: String,
    pub title: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub wall_s: Option<f64>,
    pub conclusion: Option<String>,
    pub runner_s: i64,
    pub setup_s: i64,
    pub test_s: i64,
    pub post_s: i64,
    pub queue_s: i64,
    pub idle_s: f64,
    pub saturated_s: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub key: String,
    pub label: String,
    pub description: String,
    pub unit: Unit,
    pub value: Option<f64>,
    pub previous: Option<f64>,
    pub limit: Option<f64>,
    pub better: Better,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneStat {
    pub lane: String,
    pub shards: i64,
    pub target_s: i64,
    pub ceiling_s: i64,
    pub slowest_job: String,
    pub slowest_s: i64,
    pub previous_slowest_s: Option<i64>,
    pub runner_s: i64,
    pub setup_s: i64,
    pub test_s: i64,
    pub idle_s: f64,
    pub saturated_s: f64,
    pub cpu_avg: Option<f64>,
    pub mem_peak_mb: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Runner {
    pub job: String,
    pub lane: String,
    pub shard: Option<i64>,
    pub of: Option<i64>,
    pub runner: String,
    pub conclusion: Option<String>,
    pub queued_s: Option<i64>,
    pub started_at: i64,
    pub ended_at: i64,
    pub secs: i64,
    pub cores: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub cpu_p95: Option<f64>,
    pub iowait_avg: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    pub mem_total_mb: Option<f64>,
    pub swap_peak_mb: Option<f64>,
    pub load1_max: Option<f64>,
    pub psi_cpu_max: Option<f64>,
    pub idle_s: Option<f64>,
    pub saturated_s: Option<f64>,
    pub read_mb: Option<f64>,
    pub write_mb: Option<f64>,
    pub steps: Vec<Step>,
    pub units: Vec<UnitSpan>,
    pub tasks: Vec<TaskSpan>,
    pub samples: Option<Samples>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub no: i64,
    pub name: String,
    pub phase: Phase,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub conclusion: Option<String>,
    pub idle_s: Option<f64>,
    pub saturated_s: Option<f64>,
    pub iowait_avg: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitSpan {
    pub unit: String,
    pub started_ms: i64,
    pub ended_ms: Option<i64>,
    pub ms: Option<i64>,
    pub outcome: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSpan {
    pub task: String,
    pub started_ms: i64,
    pub ended_ms: Option<i64>,
    pub ms: i64,
    pub outcome: String,
    pub cpu_s: Option<f64>,
}

/// A runner's readings as columns, `t` in seconds after `t0`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Samples {
    pub t0: i64,
    pub t: Vec<i64>,
    pub cpu: Vec<f64>,
    pub mem_mb: Vec<f64>,
    pub iowait: Vec<Option<f64>>,
    pub load1: Vec<Option<f64>>,
    pub psi_cpu: Vec<Option<f64>>,
    pub psi_mem: Vec<Option<f64>>,
    pub psi_io: Vec<Option<f64>>,
    pub procs: Vec<Option<i64>>,
}

/// The index and one document per run, newest run first.
pub struct Export {
    pub index: Index,
    pub runs: Vec<RunDocument>,
}

/// What a step is for: runner start and stop, the setup and install actions, the lane's own test step, or the rest.
pub fn phase(step: &str, lane: &str) -> Phase {
    if step.starts_with("Post ") || step == "Complete job" {
        Phase::Post
    } else if step.contains("install-test-deps") || step.starts_with("pnpm install") {
        Phase::Install
    } else if step == "Set up job" || step.starts_with("Run actions/") || step.starts_with("Run ./.github/actions/") {
        Phase::Setup
    } else if step == lane || step == "Run the e2e tests" {
        Phase::Tests
    } else {
        Phase::Other
    }
}

/// The commit a run built: the sha most of its jobs name.
pub fn sha_of(rows: &RunnerRows) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for job in rows.jobs.iter().filter(|j| !j.sha.is_empty()) {
        *counts.entry(job.sha.as_str()).or_default() += 1;
    }
    counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0))).map(|(sha, _)| sha.to_string()).unwrap_or_default()
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn same_job(a: &str, b: &str) -> bool {
    job_name::job_name(a) == job_name::job_name(b)
}

/// A shard job's place in its lane: `rust-flow 16/29` is 16 of 29.
fn shard_of(job: &str) -> Option<(i64, i64)> {
    let (_, params) = job_name::split(job);
    let (n, of) = params?.split_once('/')?;
    Some((n.trim().parse().ok()?, of.trim().parse().ok()?))
}

#[derive(Default)]
struct PhaseSeconds {
    setup: i64,
    install: i64,
    tests: i64,
    post: i64,
}

/// A runner and what the run's totals need of it beyond the page's fields.
struct Built {
    runner: Runner,
    seconds: PhaseSeconds,
    sampled_s: f64,
    test_cpu: Vec<f64>,
}

fn step_of(step: &CiStep, lane: &str) -> Step {
    let name = step.step.clone().unwrap_or_default();
    Step {
        no: step.step_no,
        phase: phase(&name, lane),
        name,
        started_at: step.started,
        ended_at: step.completed,
        conclusion: step.conclusion.clone(),
        idle_s: step.idle_s,
        saturated_s: step.saturated_s,
        iowait_avg: step.iowait_avg,
    }
}

fn samples_of(readings: &[&CiSample]) -> Option<Samples> {
    let t0 = readings.first()?.t;
    let column = |f: &dyn Fn(&CiSample) -> Option<f64>| readings.iter().map(|s| f(s)).collect::<Vec<_>>();
    Some(Samples {
        t0,
        t: readings.iter().map(|s| s.t - t0).collect(),
        cpu: readings.iter().map(|s| s.cpu).collect(),
        mem_mb: readings.iter().map(|s| s.mem_used_mb).collect(),
        iowait: column(&|s| s.iowait_pct),
        load1: column(&|s| s.load1),
        psi_cpu: column(&|s| s.psi_cpu),
        psi_mem: column(&|s| s.psi_mem),
        psi_io: column(&|s| s.psi_io),
        procs: readings.iter().map(|s| s.procs_running).collect(),
    })
}

fn unit_of(unit: &CiUnit) -> UnitSpan {
    UnitSpan { unit: unit.unit.clone(), started_ms: unit.started_ms, ended_ms: unit.ended_ms, ms: unit.ms, outcome: unit.outcome.clone() }
}

fn build(job: &CiJob, started: i64, rows: &RunnerRows, thresholds: &Thresholds) -> Built {
    let lane = job_name::stage(&job.job).to_string();
    let mut steps: Vec<Step> = rows.steps.iter().filter(|s| same_job(&s.job, &job.job)).map(|s| step_of(s, &lane)).collect();
    let mut seconds = PhaseSeconds::default();
    for step in &steps {
        let (Some(from), Some(to)) = (step.started_at, step.ended_at) else { continue };
        let s = (to - from).max(0);
        match step.phase {
            Phase::Setup => seconds.setup += s,
            Phase::Install => seconds.install += s,
            Phase::Tests => seconds.tests += s,
            Phase::Post => seconds.post += s,
            Phase::Queue | Phase::Other => {}
        }
    }
    if let Some(queued) = job.queued_s.filter(|q| *q > 0) {
        let queue = Step { no: 0, name: "Queued".into(), phase: Phase::Queue, started_at: Some(started - queued), ended_at: Some(started), conclusion: None, idle_s: None, saturated_s: None, iowait_avg: None };
        steps.insert(0, queue);
    }
    let readings: Vec<&CiSample> = rows.samples.iter().filter(|s| same_job(&s.job, &job.job)).collect();
    let tests: Vec<(i64, i64)> = steps.iter().filter(|s| s.phase == Phase::Tests).filter_map(|s| Some((s.started_at?, s.ended_at?))).collect();
    let test_cpu = readings.iter().filter(|r| tests.iter().any(|(from, to)| *from <= r.t && r.t < *to)).map(|r| r.cpu).collect();
    let sampled_s = match (readings.first(), readings.last()) {
        (Some(first), Some(last)) => job.duration_s.unwrap_or((last.t - first.t + thresholds.sample_s) as f64),
        _ => 0.0,
    };
    let shard = shard_of(&job.job);
    let runner = Runner {
        job: job.job.clone(),
        lane,
        shard: shard.map(|s| s.0),
        of: shard.map(|s| s.1),
        runner: job.runner.clone().unwrap_or_default(),
        conclusion: job.conclusion.clone(),
        queued_s: job.queued_s,
        started_at: started,
        ended_at: started + job.secs,
        secs: job.secs,
        cores: job.cores,
        cpu_avg: job.cpu_avg,
        cpu_p95: job.cpu_p95,
        iowait_avg: job.iowait_avg,
        mem_peak_mb: job.mem_peak_mb,
        mem_total_mb: job.mem_total_mb,
        swap_peak_mb: job.swap_peak_mb,
        load1_max: job.load1_max,
        psi_cpu_max: job.psi_cpu_max,
        idle_s: job.idle_s,
        saturated_s: job.saturated_s,
        read_mb: job.read_mb,
        write_mb: job.write_mb,
        steps,
        units: rows.units.iter().filter(|u| same_job(&u.job, &job.job)).map(unit_of).collect(),
        tasks: Vec::new(),
        samples: samples_of(&readings),
    };
    Built { runner, seconds, sampled_s, test_cpu }
}

/// The runner a task ran on: the shard job it names, else the one runner of its lane whose unit ended with it, else whose unit was running when it ended.
fn owner(task: &CiTask, runners: &[Built]) -> Option<usize> {
    if let Some(at) = task.shard.as_deref().and_then(|shard| runners.iter().position(|b| same_job(&b.runner.job, shard))) {
        return Some(at);
    }
    let end = task.ended_ms?;
    let lane = job_name::stage(&task.job);
    let in_lane: Vec<usize> = (0..runners.len()).filter(|i| runners[*i].runner.lane == lane).collect();
    let candidates = if in_lane.is_empty() { (0..runners.len()).collect() } else { in_lane };
    let only = |hit: &dyn Fn(&UnitSpan) -> bool| {
        let found: Vec<usize> = candidates.iter().copied().filter(|i| runners[*i].runner.units.iter().any(hit)).collect();
        (found.len() == 1).then(|| found[0])
    };
    only(&|u| u.ended_ms == Some(end)).or_else(|| only(&|u| u.started_ms <= end && u.ended_ms.is_some_and(|e| end <= e)))
}

fn budget(key: &str, label: &str, description: String, unit: Unit, value: Option<f64>, limit: f64, better: Better) -> Budget {
    let verdict = match value {
        None => Verdict::NoData,
        Some(v) if (better == Better::Lower && v <= limit) || (better == Better::Higher && v >= limit) => Verdict::Within,
        Some(_) => Verdict::Over,
    };
    Budget { key: key.into(), label: label.into(), description, unit, value, previous: None, limit: Some(limit), better, verdict }
}

fn conclusion_of(runners: &[Built]) -> Option<String> {
    let all: Vec<&str> = runners.iter().filter_map(|b| b.runner.conclusion.as_deref()).collect();
    if runners.is_empty() {
        None
    } else if all.iter().any(|c| matches!(*c, "failure" | "timed_out")) {
        Some("failure".into())
    } else if all.contains(&"cancelled") {
        Some("cancelled".into())
    } else {
        Some("success".into())
    }
}

fn lanes_of(runners: &[Built], limit_of: &dyn Fn(&str) -> LaneLimit) -> Vec<LaneStat> {
    let mut by_lane: BTreeMap<&str, Vec<&Built>> = BTreeMap::new();
    for b in runners.iter().filter(|b| b.runner.shard.is_some()) {
        by_lane.entry(b.runner.lane.as_str()).or_default().push(b);
    }
    by_lane
        .into_iter()
        .map(|(lane, list)| {
            let slowest = list.iter().fold(list[0], |worst, b| if b.runner.secs > worst.runner.secs { b } else { worst });
            let weighted: Vec<(f64, f64)> = list.iter().filter_map(|b| Some((b.runner.cpu_avg?, b.runner.secs as f64))).collect();
            let weight: f64 = weighted.iter().map(|w| w.1).sum();
            let limit = limit_of(lane);
            LaneStat {
                lane: lane.to_string(),
                shards: list.iter().filter_map(|b| b.runner.of).max().unwrap_or(0).max(list.len() as i64),
                target_s: limit.target_s,
                ceiling_s: limit.ceiling_s,
                slowest_job: slowest.runner.job.clone(),
                slowest_s: slowest.runner.secs,
                previous_slowest_s: None,
                runner_s: list.iter().map(|b| b.runner.secs).sum(),
                setup_s: list.iter().map(|b| b.seconds.setup + b.seconds.install).sum(),
                test_s: list.iter().map(|b| b.seconds.tests).sum(),
                idle_s: list.iter().filter_map(|b| b.runner.idle_s).sum(),
                saturated_s: list.iter().filter_map(|b| b.runner.saturated_s).sum(),
                cpu_avg: (weight > 0.0).then(|| round1(weighted.iter().map(|(cpu, w)| cpu * w).sum::<f64>() / weight)),
                mem_peak_mb: list.iter().filter_map(|b| b.runner.mem_peak_mb).reduce(f64::max),
            }
        })
        .collect()
}

fn budgets_of(runners: &[Built], lanes: &[LaneStat], totals: &RunTotals, thresholds: &Thresholds) -> Vec<Budget> {
    let sampled: Vec<&Built> = runners.iter().filter(|b| b.runner.samples.is_some()).collect();
    let sampled_s: f64 = sampled.iter().map(|b| b.sampled_s).sum();
    let idle_s: f64 = sampled.iter().filter_map(|b| b.runner.idle_s).sum();
    let test_cpu: Vec<f64> = runners.iter().flat_map(|b| b.test_cpu.iter().copied()).collect();
    let mut budgets = vec![
        budget("wall", "Wall time", "From the first queued job to the last finished one.".into(), Unit::Seconds, totals.wall_s, WALL_S, Better::Lower),
        budget("queue", "Longest queue", "The longest any job waited for a runner.".into(), Unit::Seconds, runners.iter().filter_map(|b| b.runner.queued_s).max().map(|q| q as f64), QUEUE_S, Better::Lower),
        budget(
            "setup-share",
            "Setup share",
            "Runner time spent in setup and teardown steps instead of tests.".into(),
            Unit::Percent,
            (totals.runner_s > 0).then(|| round1((totals.setup_s + totals.post_s) as f64 * 100.0 / totals.runner_s as f64)),
            SETUP_SHARE_PCT,
            Better::Lower,
        ),
        budget("idle-share", "Idle share", format!("Sampled runner time with CPU under {} %.", thresholds.idle_cpu_pct), Unit::Percent, (sampled_s > 0.0).then(|| round1(idle_s * 100.0 / sampled_s)), IDLE_SHARE_PCT, Better::Lower),
        budget(
            "cpu-during-tests",
            "CPU during tests",
            "Mean CPU of the samples taken while test steps ran.".into(),
            Unit::Percent,
            (!test_cpu.is_empty()).then(|| round1(test_cpu.iter().sum::<f64>() / test_cpu.len() as f64)),
            TEST_CPU_PCT,
            Better::Higher,
        ),
        budget("mem-peak", "Memory peak", "The most memory any one runner used.".into(), Unit::Megabytes, runners.iter().filter_map(|b| b.runner.mem_peak_mb).reduce(f64::max), MEM_PEAK_MB, Better::Lower),
    ];
    for lane in lanes {
        let shards = format!("{} shard{}", lane.shards, if lane.shards == 1 { "" } else { "s" });
        let description = format!("The slowest of {shards}, setup included, against the lane ceiling.");
        budgets.push(budget(&format!("lane:{}", lane.lane), &format!("{} slowest shard", lane.lane), description, Unit::Seconds, Some(lane.slowest_s as f64), lane.ceiling_s as f64, Better::Lower));
    }
    budgets
}

fn document(run: RunRows, generated_at: i64, thresholds: &Thresholds, limit_of: &dyn Fn(&str) -> LaneLimit) -> RunDocument {
    let rows = &run.rows;
    let mut runners: Vec<Built> = rows
        .jobs
        .iter()
        .filter(|j| j.conclusion.as_deref() != Some("skipped"))
        .filter_map(|j| Some(build(j, j.started?, rows, thresholds)))
        .collect();
    let first_queued = |b: &Built| b.runner.started_at - b.runner.queued_s.unwrap_or(0);
    runners.sort_by(|a, b| (first_queued(a), &a.runner.lane, a.runner.shard.unwrap_or(0), &a.runner.job).cmp(&(first_queued(b), &b.runner.lane, b.runner.shard.unwrap_or(0), &b.runner.job)));
    for task in &rows.tasks {
        let Some(started_ms) = task.started_ms else { continue };
        if let Some(at) = owner(task, &runners) {
            runners[at].runner.tasks.push(TaskSpan { task: task.task.clone(), started_ms, ended_ms: task.ended_ms, ms: task.ms, outcome: task.outcome.clone(), cpu_s: task.cpu_s });
        }
    }
    let started_at = runners.iter().map(first_queued).min();
    let ended_at = runners.iter().map(|b| b.runner.ended_at).max();
    let sum = |f: &dyn Fn(&Built) -> i64| runners.iter().map(f).sum::<i64>();
    let totals = RunTotals {
        run_id: run.run_id.clone(),
        sha: sha_of(rows),
        title: run.title.clone(),
        started_at: started_at.unwrap_or(0),
        ended_at,
        wall_s: started_at.zip(ended_at).map(|(from, to)| (to - from) as f64),
        conclusion: conclusion_of(&runners),
        runner_s: sum(&|b| b.runner.secs),
        setup_s: sum(&|b| b.seconds.setup + b.seconds.install),
        test_s: sum(&|b| b.seconds.tests),
        post_s: sum(&|b| b.seconds.post),
        queue_s: sum(&|b| b.runner.queued_s.unwrap_or(0)),
        idle_s: runners.iter().filter_map(|b| b.runner.idle_s).sum(),
        saturated_s: runners.iter().filter_map(|b| b.runner.saturated_s).sum(),
    };
    let lanes = lanes_of(&runners, limit_of);
    let budgets = budgets_of(&runners, &lanes, &totals, thresholds);
    RunDocument { ok: true, schema: RUN_SCHEMA, generated_at, run: totals, thresholds: *thresholds, budgets, lanes, runners: runners.into_iter().map(|b| b.runner).collect() }
}

/// Fills each budget and lane with what the same key measured in the run exported before.
fn compare(current: &mut RunDocument, before: &RunDocument) {
    for b in &mut current.budgets {
        b.previous = before.budgets.iter().find(|p| p.key == b.key).and_then(|p| p.value);
    }
    for lane in &mut current.lanes {
        lane.previous_slowest_s = before.lanes.iter().find(|p| p.lane == lane.lane).map(|p| p.slowest_s);
    }
}

fn summary(doc: &RunDocument) -> RunSummary {
    let r = &doc.run;
    RunSummary {
        run_id: r.run_id.clone(),
        sha: r.sha.clone(),
        title: r.title.clone(),
        started_at: r.started_at,
        ended_at: r.ended_at,
        wall_s: r.wall_s,
        conclusion: r.conclusion.clone(),
        runner_s: r.runner_s,
        runners: doc.runners.len(),
        budgets_over: doc.budgets.iter().filter(|b| b.verdict == Verdict::Over).count(),
        budgets_total: doc.budgets.iter().filter(|b| b.limit.is_some()).count(),
    }
}

/// The index and the run documents for `runs`, newest first; each run's budgets are compared with the run exported before it.
pub fn export(runs: Vec<RunRows>, generated_at: i64, thresholds: Thresholds, limit_of: &dyn Fn(&str) -> LaneLimit) -> Export {
    let mut docs: Vec<RunDocument> = runs.into_iter().map(|run| document(run, generated_at, &thresholds, limit_of)).collect();
    docs.sort_by(|a, b| (b.run.started_at, &b.run.run_id).cmp(&(a.run.started_at, &a.run.run_id)));
    for i in 1..docs.len() {
        let (newer, older) = docs.split_at_mut(i);
        compare(&mut newer[i - 1], &older[0]);
    }
    let index = Index { ok: true, schema: INDEX_SCHEMA, generated_at, runs: docs.iter().map(summary).collect() };
    Export { index, runs: docs }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLDS: Thresholds = Thresholds { idle_cpu_pct: 25.0, saturated_cpu_pct: 90.0, saturated_psi_pct: 20.0, sample_s: 5 };

    fn limits(lane: &str) -> LaneLimit {
        if lane == "rust-flow" { LaneLimit { target_s: 300, ceiling_s: 600 } } else { LaneLimit { target_s: 300, ceiling_s: 300 } }
    }

    fn job(name: &str, started: i64, secs: i64, queued: i64) -> CiJob {
        CiJob {
            run_id: "1".into(), area: String::new(), job: name.into(), sha: "abc".into(), ts: started, kind: String::new(), secs, queued: 0, conclusion: Some("success".into()), started: Some(started), group_key: None,
            step: None, excerpt: None, queued_s: Some(queued), runner: Some(format!("GitHub Actions {name}")), workflow: None, cores: Some(4), samples: None, cpu_avg: Some(50.0), cpu_p95: None, cpu_max: None,
            iowait_avg: None, mem_avg_mb: None, mem_peak_mb: Some(1000.0), mem_total_mb: None, swap_peak_mb: None, load1_max: None, psi_cpu_max: None, psi_mem_max: None, psi_io_max: None, read_mb: None,
            write_mb: None, duration_s: Some(20.0), idle_s: Some(5.0), saturated_s: Some(10.0),
        }
    }

    fn step(job: &str, no: i64, name: &str, from: i64, to: i64) -> CiStep {
        CiStep { run_id: "1".into(), job: job.into(), step_no: no, step: Some(name.into()), started: Some(from), completed: Some(to), duration_s: None, conclusion: Some("success".into()), idle_s: None, saturated_s: None, iowait_avg: None }
    }

    fn sample(job: &str, t: i64, cpu: f64) -> CiSample {
        CiSample { run_id: "1".into(), job: job.into(), t, cpu, mem_used_mb: 500.0, mem_total_mb: None, iowait_pct: None, load1: None, swap_used_mb: None, psi_cpu: None, psi_mem: None, psi_io: None, procs_running: None, read_kb: None, write_kb: None }
    }

    fn unit(job: &str, name: &str, from: i64, to: i64) -> CiUnit {
        CiUnit { run_id: "1".into(), job: job.into(), stage: "rust-flow".into(), unit: name.into(), started_ms: from, ended_ms: Some(to), ms: Some(to - from), outcome: "ran".into() }
    }

    fn task(name: &str, from: i64, to: i64, shard: Option<&str>) -> CiTask {
        CiTask {
            run_id: "1".into(), area: String::new(), task: name.into(), hash: "h".into(), sha: "abc".into(), ts: 0, job: "rust-flow".into(), outcome: "ran".into(), ms: to - from, passed: 1, started_ms: Some(from),
            ended_ms: Some(to), cpu_s: None, workflow: None, gh_job: None, cache_stage: None, attempt: None, restored_key: None, dir_has_hash: None, db_has_hash: None, miss_reason: None, miss_detail: None,
            cores_used: None, concurrent: None, cpu_avg: None, mem_peak_mb: None, shard: shard.map(String::from),
        }
    }

    fn run(id: &str, rows: RunnerRows) -> RunRows {
        RunRows { run_id: id.into(), title: format!("commit of {id}"), rows }
    }

    #[test]
    fn given_the_step_names_of_a_lane_job_when_classified_then_each_lands_in_the_phase_the_page_colours() {
        // Given the steps a rust-flow shard and the setup job run
        // When each is classified for its lane
        let of = |name: &str| phase(name, "rust-flow");
        // Then runner start, checkout and the local actions are setup, the deps install is install, the lane's step is tests and teardown is post
        assert_eq!([of("Set up job"), of("Run actions/checkout@11d5"), of("Run ./.github/actions/setup-job"), of("Run ./.github/actions/hosted-stats")], [Phase::Setup; 4]);
        assert_eq!([of("Run ./.github/actions/install-test-deps"), of("pnpm install, joined")], [Phase::Install; 2]);
        assert_eq!([of("rust-flow"), of("Run the e2e tests")], [Phase::Tests; 2]);
        assert_eq!([of("Post Run ./.github/actions/install-test-deps"), of("Complete job")], [Phase::Post; 2]);
        // And a third-party action or a plain step is other
        assert_eq!([of("Run pnpm/action-setup@b906"), of("The test plan"), of("node-checks")], [Phase::Other; 3]);
    }

    #[test]
    fn given_a_queued_shard_with_steps_and_samples_when_exported_then_its_runner_has_a_queue_step_its_phases_and_its_readings() {
        // Given a shard that waited 3 s, set up for 10 s, tested for 20 s and tore down, with readings every 5 s
        let shard = "rust-flow 1/2";
        let rows = RunnerRows {
            jobs: vec![job(shard, 100, 40, 3)],
            steps: vec![step(shard, 1, "Set up job", 100, 110), step(shard, 2, "rust-flow", 110, 130), step(shard, 3, "Complete job", 130, 131)],
            samples: vec![sample(shard, 105, 10.0), sample(shard, 115, 80.0), sample(shard, 125, 60.0), sample(shard, 130, 99.0)],
            ..RunnerRows::default()
        };
        // When the run is exported
        let doc = &export(vec![run("7", rows)], 9, THRESHOLDS, &limits).runs[0];
        // Then the runner is shard 1 of 2 of its lane, queued from 97 to 100, its steps in their phases
        let r = &doc.runners[0];
        assert_eq!((r.lane.as_str(), r.shard, r.of, r.started_at, r.ended_at), ("rust-flow", Some(1), Some(2), 100, 140));
        assert_eq!(r.steps.iter().map(|s| (s.no, s.phase, s.started_at)).collect::<Vec<_>>(), [(0, Phase::Queue, Some(97)), (1, Phase::Setup, Some(100)), (2, Phase::Tests, Some(110)), (3, Phase::Post, Some(130))]);
        // And its readings are offsets from the first
        let samples = r.samples.as_ref().unwrap();
        assert_eq!((samples.t0, samples.t.clone(), samples.cpu.len()), (105, vec![0, 10, 20, 25], 4));
        // And the run starts when the job was queued, its CPU during tests averages the two readings inside the test step (the one at its end is not)
        assert_eq!((doc.run.started_at, doc.run.wall_s, doc.run.setup_s, doc.run.test_s, doc.run.post_s), (97, Some(43.0), 10, 20, 1));
        let cpu = doc.budgets.iter().find(|b| b.key == "cpu-during-tests").unwrap();
        assert_eq!((cpu.value, cpu.verdict), (Some(70.0), Verdict::Within));
    }

    #[test]
    fn given_tasks_with_and_without_a_shard_when_exported_then_each_lands_on_the_runner_that_ran_it() {
        // Given two shards of a lane running units side by side, a task naming its shard, one ending with a unit, one ending while only crate-a's unit ran,
        // one ending while both ran and one outside every unit
        let (a, b) = ("rust-flow 1/2", "rust-flow 2/2");
        let rows = RunnerRows {
            jobs: vec![job(a, 100, 60, 1), job(b, 100, 60, 1)],
            units: vec![unit(a, "crate-a", 110_000, 150_000), unit(b, "crate-b", 110_000, 140_000)],
            tasks: vec![
                task("crate-x:named", 111_000, 112_000, Some(b)),
                task("crate-a:flow", 120_000, 150_000, None),
                task("crate-b:lint", 115_000, 120_000, None),
                task("other:t", 1, 2, None),
                task("crate-a:late", 145_000, 148_000, None),
            ],
            ..RunnerRows::default()
        };
        // When exported
        let doc = &export(vec![run("7", rows)], 9, THRESHOLDS, &limits).runs[0];
        // Then the named task is on its shard, the two that ended with or inside crate-a's unit alone are on a, and the ambiguous and stray ones are on neither
        let names = |job: &str| doc.runners.iter().find(|r| r.job == job).unwrap().tasks.iter().map(|t| t.task.as_str()).collect::<Vec<_>>();
        assert_eq!((names(a), names(b)), (vec!["crate-a:flow", "crate-a:late"], vec!["crate-x:named"]));
    }

    #[test]
    fn given_two_runs_when_exported_then_the_newer_is_first_and_its_budgets_and_lanes_compare_with_the_older() {
        // Given an older run whose shard took 700 s against the 600 s ceiling and a newer one whose shard took 400 s
        let older = RunnerRows { jobs: vec![job("rust-flow 1/1", 1000, 700, 0)], ..RunnerRows::default() };
        let newer = RunnerRows { jobs: vec![job("rust-flow 1/1", 5000, 400, 200), job("ci-gate", 5500, 5, 0)], ..RunnerRows::default() };
        // When both are exported
        let out = export(vec![run("1", older), run("2", newer)], 9, THRESHOLDS, &limits);
        // Then the index lists the newer run first with its budget counts
        assert_eq!(out.index.runs.iter().map(|r| r.run_id.as_str()).collect::<Vec<_>>(), ["2", "1"]);
        let lane = |doc: &RunDocument| doc.budgets.iter().find(|b| b.key == "lane:rust-flow").cloned().unwrap();
        assert_eq!((lane(&out.runs[0]).value, lane(&out.runs[0]).previous, lane(&out.runs[0]).verdict), (Some(400.0), Some(700.0), Verdict::Within));
        assert_eq!((lane(&out.runs[1]).previous, lane(&out.runs[1]).verdict), (None, Verdict::Over));
        assert_eq!(out.runs[0].lanes[0].previous_slowest_s, Some(700));
        // And the queue of 200 s is over its 120 s budget, the gate is no lane, and a run with no sampled runner has no idle share
        let newest = &out.index.runs[0];
        assert_eq!((newest.budgets_total, newest.budgets_over, newest.runners), (7, 1, 2));
        assert_eq!(out.runs[0].lanes.iter().map(|l| l.lane.as_str()).collect::<Vec<_>>(), ["rust-flow"]);
        let idle = out.runs[0].budgets.iter().find(|b| b.key == "idle-share").unwrap();
        assert_eq!((idle.value, idle.verdict), (None, Verdict::NoData));
    }

    #[test]
    fn given_a_skipped_job_and_one_that_never_started_when_exported_then_neither_is_a_runner() {
        // Given a lane job GitHub skipped and a row the sampler made before the job's timings arrived
        let mut skipped = job("browser 1/1", 100, 0, 0);
        skipped.conclusion = Some("skipped".into());
        let mut unstarted = job("core-tests-1", 100, 0, 0);
        unstarted.started = None;
        let rows = RunnerRows { jobs: vec![skipped, unstarted, job("setup", 90, 30, 2)], ..RunnerRows::default() };
        // When exported
        let doc = &export(vec![run("7", rows)], 9, THRESHOLDS, &limits).runs[0];
        // Then only the setup job is drawn, and the run is a success
        assert_eq!((doc.runners.iter().map(|r| r.job.as_str()).collect::<Vec<_>>(), doc.run.conclusion.as_deref()), (vec!["setup"], Some("success")));
    }
}
