//! The CI database: what CI used to send to HEALTH_RPT through ORDS (test runs, usage of the commands, health reports, the ledger of tasks and jobs),
//! kept as one SQLite file. A hosted job writes its rows to a plain local file (`local_path`); the report job merges the jobs' files into
//! the shared database, which lives sealed (XChaCha20-Poly1305 under `CI_DB_KEY`) on the state ref at `STATE_PATH`. Rows are never
//! secret, but the file is sealed so the state ref carries nothing readable without the key.
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
pub use super::raw_db::Connection;
use super::ledger_store;
use ci_store::application::ports::CiReport;
use ci_store::domain::jobs::{CiJobResources, CiStepResources};
use ci_store::domain::records::{CiCommand, CiJob, CiRun, CiStep};
use ci_store::domain::metrics::CiMetric;
use ci_store::domain::rows::{HealthReport, TestResult, WfUsage};
use ci_store::domain::records::{CiCacheEvent, CiConcurrency, CiMissReason, CiTask, CiTaskResources, CiTest, CiUnit};
pub use ci_store::domain::records::{CiTestStep, CiTestTotal};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const STATE_PATH: &str = "ci/ci.sqlite.sealed";
pub const KEY: &str = "CI_DB_KEY";
const MAGIC: &[u8] = b"WFCIDB1\n";
/// The same sealing over the database compressed first. Plain, the file passed the 100 MB GitHub takes for one file, and every push of it was refused.
const MAGIC_COMPRESSED: &[u8] = b"WFCIDB2\n";
/// The tables a JSON row goes to; the ledger's own tables (`CI_JOB`, `CI_TASK`) are typed and made by `ensure_ledger`.
pub const ROW_TABLES: [&str; 3] = ["TEST_RESULTS", "WF_USAGE", "HEALTH_REPORTS"];

/// The job's local database: `WF_CI_DB` when set (`off` for none), else `$RUNNER_TEMP/wf-ci-db/rows.sqlite` on a GitHub Actions runner,
/// else none.
pub fn local_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("WF_CI_DB").filter(|p| !p.is_empty()) {
        return (path != "off").then(|| PathBuf::from(path));
    }
    let temp = std::env::var_os("RUNNER_TEMP").filter(|_| std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true"))?;
    Some(PathBuf::from(temp).join("wf-ci-db").join("rows.sqlite"))
}

fn open_at(path: &Path) -> Result<Connection, String> {
    Connection::open(path)
}

fn checked_table(table: &str) -> Result<(), String> {
    if ROW_TABLES.contains(&table) {
        Ok(())
    } else {
        Err(format!("ci database: {table} is not one of {}", ROW_TABLES.join(", ")))
    }
}

/// The typed tables of the CI ledger, as `HEALTH_RPT` had them, and the parallelism telemetry (`docs/solutions/ci/parallelism-telemetry.md`).
pub fn ensure_ledger(conn: &Connection) -> Result<(), String> {
    ensure_store(conn.path())
}

/// The tables of the families that moved to `ci-store`, made in the ledger file at `path` by its migrations (what `ensure_ledger` does for the rest).
pub fn ensure_store(path: &Path) -> Result<(), String> {
    ledger_store::migrate(path)
}

/// Inserts `row` into `table` of the database at `path` once: the same row recorded twice (a retried step) is one row.
pub fn insert_at(path: &Path, table: &str, row: &Map<String, Value>) -> Result<(), String> {
    checked_table(table)?;
    let key = {
        use sha2::Digest;
        hex::encode(sha2::Sha256::digest(Value::Object(row.clone()).to_string().as_bytes()))
    };
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    ledger_store::with_store(path, async |store| match table {
        "TEST_RESULTS" => store.record_test_result(&TestResult::from_json(key, ts, row)).await,
        "WF_USAGE" => store.record_wf_usage(&WfUsage::from_json(key, ts, row)).await,
        _ => store.record_health_report(&HealthReport::from_json(key, ts, row)).await,
    })
}

/// Records `row` in the job's local database when there is one (a hosted run); elsewhere it does nothing. Best effort: the failure is
/// returned for the caller to log, never to fail a command.
pub fn record(table: &str, row: &Map<String, Value>) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    insert_at(&path, table, row).map(|()| true)
}

/// One task of a CI run's Nx ledger (`CI_TASK`).
#[derive(Debug, Clone, Default)]
pub struct LedgerTask {
    pub run: String,
    pub sha: String,
    pub ts: i64,
    pub job: String,
    pub task: String,
    pub hash: String,
    pub outcome: String,
    pub ms: i64,
    pub passed: bool,
    /// The interval Nx reports (epoch ms; 0 when unknown) and the task's share of the stage's CPU seconds.
    pub started_ms: i64,
    pub ended_ms: i64,
    pub cpu_s: f64,
    /// Where the job's Nx cache came from, to explain a miss: the workflow, the job, the cache stage with its shard (`core-tests-1of3`), the attempt, the key the
    /// restore matched, and whether the restored `cache/` directory and Nx's own `cache_outputs` table held this task's hash (`None`: not checked).
    pub workflow: Option<String>,
    pub gh_job: Option<String>,
    pub cache_stage: Option<String>,
    pub attempt: Option<String>,
    pub restored_key: Option<String>,
    pub dir_has_hash: Option<bool>,
    pub db_has_hash: Option<bool>,
}

/// The area whose jobs this process records: one run holds several, and a job name repeats across them.
fn ci_area() -> String {
    std::env::var("WF_CI_AREA").unwrap_or_default()
}

impl From<&LedgerTask> for CiTask {
    fn from(t: &LedgerTask) -> Self {
        CiTask {
            run_id: t.run.clone(),
            area: ci_area(),
            task: t.task.clone(),
            hash: t.hash.clone(),
            sha: t.sha.clone(),
            ts: t.ts,
            job: t.job.clone(),
            outcome: t.outcome.clone(),
            ms: t.ms,
            passed: i64::from(t.passed),
            started_ms: Some(t.started_ms),
            ended_ms: Some(t.ended_ms),
            cpu_s: Some(t.cpu_s),
            workflow: t.workflow.clone(),
            gh_job: t.gh_job.clone(),
            cache_stage: t.cache_stage.clone(),
            attempt: t.attempt.clone(),
            restored_key: t.restored_key.clone(),
            dir_has_hash: t.dir_has_hash.map(i64::from),
            db_has_hash: t.db_has_hash.map(i64::from),
            miss_reason: None,
            miss_detail: None,
            cores_used: None,
            concurrent: None,
            cpu_avg: None,
            mem_peak_mb: None,
        }
    }
}

/// A database written before the intervals existed lacks them: they read as 0.
impl From<CiTask> for LedgerTask {
    fn from(t: CiTask) -> Self {
        LedgerTask {
            run: t.run_id,
            sha: t.sha,
            ts: t.ts,
            job: t.job,
            task: t.task,
            hash: t.hash,
            outcome: t.outcome,
            ms: t.ms,
            passed: t.passed != 0,
            started_ms: t.started_ms.unwrap_or(0),
            ended_ms: t.ended_ms.unwrap_or(0),
            cpu_s: t.cpu_s.unwrap_or(0.0),
            workflow: t.workflow,
            gh_job: t.gh_job,
            cache_stage: t.cache_stage,
            attempt: t.attempt,
            restored_key: t.restored_key,
            dir_has_hash: t.dir_has_hash.map(|v| v != 0),
            db_has_hash: t.db_has_hash.map(|v| v != 0),
        }
    }
}

fn tasks_into(tasks: Vec<CiTask>) -> Vec<LedgerTask> {
    tasks.into_iter().map(Into::into).collect()
}

/// Writes tasks to the `CI_TASK` table of the ledger file at `path`. A task already there (same run, task and hash) is kept once.
pub fn record_tasks_at(path: &Path, tasks: &[LedgerTask]) -> Result<(), String> {
    let report = CiReport { tasks: tasks.iter().map(CiTask::from).collect(), ..CiReport::default() };
    ledger_store::with_store(path, async |store| store.write(&report).await)
}

/// Writes tasks to the job's local database, which the report job merges into the sealed one with the other rows. Nothing is written, and `false` comes back, when this is
/// not a CI job with a local database.
pub fn record_tasks_local(tasks: &[LedgerTask]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_tasks_at(&path, tasks).map(|()| true)
}

/// The tasks of other runs than `excluding_run` under one of these hashes, in the ledger file at `path`.
pub fn tasks_with_hashes(path: &Path, hashes: &[String], excluding_run: &str) -> Result<Vec<LedgerTask>, String> {
    ledger_store::with_store(path, async |store| store.tasks_with_hashes(hashes, excluding_run).await).map(tasks_into)
}

/// The names among `tasks` that a cache replayed at least once, in the ledger file at `path`.
pub fn tasks_ever_replayed(path: &Path, tasks: &[String]) -> Result<Vec<String>, String> {
    ledger_store::with_store(path, async |store| store.tasks_ever_replayed(tasks).await)
}

/// The tasks of the newest run before `excluding_run`, in the ledger file at `path`.
pub fn previous_run_tasks(path: &Path, excluding_run: &str) -> Result<Vec<LedgerTask>, String> {
    ledger_store::with_store(path, async |store| store.previous_run_tasks(excluding_run).await).map(tasks_into)
}

/// The tasks of one run (every run when `run` is `None`) in the ledger file at `path`, oldest first; `outcome` narrows them.
pub fn tasks_in(path: &Path, run: Option<&str>, outcome: Option<&str>) -> Result<Vec<LedgerTask>, String> {
    ledger_store::with_store(path, async |store| store.tasks(run, outcome).await).map(tasks_into)
}

pub use ci_store::application::ports_insight::CiDashboard;
pub use ci_store::application::report::CiReportDocument;

/// The report document (newest runs with jobs and every step, the per-step aggregate, per-job hit rate) of the ledger file at `path`.
pub fn report_at(path: &Path, generated_at: i64, source: &str) -> Result<CiReportDocument, String> {
    ledger_store::with_store(path, async |store| ci_store::application::report::document(store, generated_at, source).await)
}

/// What the dashboard shows of the newest runs in the ledger file at `path`.
pub fn dashboard_at(path: &Path) -> Result<CiDashboard, String> {
    ledger_store::with_store(path, async |store| store.dashboard().await)
}

/// The timings of the newest runs, newest first, in the ledger file at `path`.
pub fn run_evidence_at(path: &Path) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.run_evidence().await)
}

/// Whether the run has a suggestion stored in the ledger file at `path`.
pub fn run_has_suggestion_at(path: &Path, run: &str) -> Result<bool, String> {
    ledger_store::with_store(path, async |store| store.run_has_suggestion(run).await)
}

/// The runs in which no job failed, newest first (`run`, `workflow`, `wall`, `critical`, `queue`, `ts`).
pub fn successful_runs_at(path: &Path) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.successful_runs().await)
}

/// The timed, unskipped jobs of these runs (`run`, `job`, `secs`).
pub fn job_seconds_at(path: &Path, runs: &[String]) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.job_seconds(runs).await)
}

/// Every run with its workflow, first timestamp and sha (`run`, `workflow`, `ts`, `sha`).
pub fn run_rows_at(path: &Path) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.run_workflows().await)
}

/// The parallelism profile row of one run (none when it is not stored).
pub fn run_profile_rows_at(path: &Path, run: &str) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.run_profile(run).await)
}

/// The sampled jobs of one run, by job.
pub fn job_resource_rows_at(path: &Path, run: &str) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.job_resources(run).await)
}

/// The steps of one run by job and number.
pub fn step_timing_rows_at(path: &Path, run: &str) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.step_timings(run).await)
}

/// The sampled steps of one run by job and number.
pub fn step_resource_rows_at(path: &Path, run: &str) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.step_resources(run).await)
}

/// The steps of these runs that have a duration (`run`, `step`, `secs`).
pub fn step_duration_rows_at(path: &Path, runs: &[String]) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.step_durations(runs).await)
}

/// The units that ran (`RUN_ID`, `STAGE`, `UNIT`, `MS`).
pub fn ran_unit_rows_at(path: &Path) -> Result<Vec<Value>, String> {
    ledger_store::with_store(path, async |store| store.ran_units().await)
}

/// The run of the unit that started last.
pub fn latest_unit_run_at(path: &Path) -> Result<Option<String>, String> {
    ledger_store::with_store(path, async |store| store.latest_unit_run().await)
}

/// The names of the jobs of one run.
pub fn job_names_at(path: &Path, run: &str) -> Result<Vec<String>, String> {
    ledger_store::with_store(path, async |store| store.job_names(run).await)
}

/// The workflow each run belongs to, as the run profiles of the ledger file at `path` hold it; empty when the file has none.
pub fn run_workflows(path: &Path) -> BTreeMap<String, String> {
    let runs = ledger_store::with_store(path, async |store| store.runs().await).unwrap_or_default();
    runs.into_iter().filter_map(|r| Some((r.run_id, r.workflow?))).collect()
}

/// One gauge reading (`CI_METRIC`): the same record the gauges send to Better Stack, two labels (`scope`, `name`), so both transports hold one thing.
pub struct MetricRow {
    pub run: String,
    pub ts: i64,
    pub metric: String,
    pub scope: String,
    pub name: String,
    pub value: f64,
}

/// Writes readings to the typed `CI_METRIC` table of the job's local database (the report job merges it); `false`, and nothing written, without one.
pub fn record_metrics_local(rows: &[MetricRow]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    let rows: Vec<CiMetric> = rows.iter().map(|r| CiMetric { run_id: r.run.clone(), ts: r.ts, metric: r.metric.clone(), scope: r.scope.clone(), name: r.name.clone(), value: r.value }).collect();
    ledger_store::with_store(&path, async |store| store.record_metrics(&rows).await).map(|()| true)
}

/// The readings of one run in the ledger file at `path`, oldest first.
pub fn metrics_of_run(path: &Path, run: &str) -> Result<Vec<MetricRow>, String> {
    let rows = ledger_store::with_store(path, async |store| store.metrics_of_run(run).await)?;
    Ok(rows.into_iter().map(|m| MetricRow { run: m.run_id, ts: m.ts, metric: m.metric, scope: m.scope, name: m.name, value: m.value }).collect())
}

impl From<&JobRow> for CiJob {
    fn from(j: &JobRow) -> Self {
        CiJob {
            run_id: j.run.clone(),
            area: ci_area(),
            job: j.job.clone(),
            sha: j.sha.clone(),
            ts: j.ts,
            kind: j.kind.clone(),
            secs: j.secs,
            queued: j.queued,
            conclusion: j.conclusion.clone(),
            started: j.started,
            group_key: j.group_key.clone(),
            step: j.step.clone(),
            excerpt: j.excerpt.clone(),
            queued_s: j.queued_s,
            runner: j.runner.clone(),
            workflow: None,
            cores: None,
            samples: None,
            cpu_avg: None,
            cpu_p95: None,
            cpu_max: None,
            iowait_avg: None,
            mem_avg_mb: None,
            mem_peak_mb: None,
            mem_total_mb: None,
            swap_peak_mb: None,
            load1_max: None,
            psi_cpu_max: None,
            psi_mem_max: None,
            psi_io_max: None,
            read_mb: None,
            write_mb: None,
            duration_s: None,
            idle_s: None,
            saturated_s: None,
        }
    }
}

impl From<&JobResources> for CiJobResources {
    fn from(r: &JobResources) -> Self {
        let named = |v: &str| Some(v.to_string()).filter(|v| !v.is_empty());
        CiJobResources {
            run_id: r.run.clone(),
            area: ci_area(),
            job: r.job.clone(),
            workflow: named(&r.workflow),
            runner: named(&r.runner),
            cores: Some(r.cores),
            samples: Some(r.samples),
            cpu_avg: Some(r.cpu_avg),
            cpu_p95: Some(r.cpu_p95),
            cpu_max: Some(r.cpu_max),
            iowait_avg: Some(r.iowait_avg),
            mem_avg_mb: Some(r.mem_avg_mb),
            mem_peak_mb: Some(r.mem_peak_mb),
            mem_total_mb: Some(r.mem_total_mb),
            swap_peak_mb: Some(r.swap_peak_mb),
            load1_max: Some(r.load1_max),
            psi_cpu_max: Some(r.psi_cpu_max),
            psi_mem_max: Some(r.psi_mem_max),
            psi_io_max: Some(r.psi_io_max),
            read_mb: Some(r.read_mb),
            write_mb: Some(r.write_mb),
            duration_s: Some(r.duration_s),
            idle_s: Some(r.idle_s),
            saturated_s: Some(r.saturated_s),
        }
    }
}

impl From<&StepRow> for CiStep {
    fn from(r: &StepRow) -> Self {
        CiStep {
            run_id: r.run.clone(),
            job: r.job.clone(),
            step_no: r.step_no,
            step: Some(r.step.clone()),
            started: r.started,
            completed: r.completed,
            duration_s: r.duration_s.map(|d| d as f64),
            conclusion: r.conclusion.clone(),
            idle_s: None,
            saturated_s: None,
            iowait_avg: None,
        }
    }
}

impl From<CiStep> for StepRow {
    fn from(s: CiStep) -> Self {
        StepRow { run: s.run_id, job: s.job, step_no: s.step_no, step: s.step.unwrap_or_default(), started: s.started, completed: s.completed, duration_s: s.duration_s.map(|d| d as i64), conclusion: s.conclusion }
    }
}

impl From<&CommandRow> for CiCommand {
    fn from(r: &CommandRow) -> Self {
        CiCommand {
            run_id: r.run.clone(),
            job: r.job.clone(),
            step_no: r.step_no,
            seq: r.seq,
            parent_step: r.parent_step.clone(),
            command: r.command.clone(),
            category: r.category.clone(),
            subcategory: r.subcategory.clone(),
            source: r.source.clone(),
            started_ms: r.started_ms,
            ended_ms: r.ended_ms,
            duration_ms: r.duration_ms,
            outcome: r.outcome.clone(),
        }
    }
}

impl From<&StepResources> for CiStepResources {
    fn from(r: &StepResources) -> Self {
        CiStepResources { run_id: r.run.clone(), job: r.job.clone(), step_no: r.step_no, step: Some(r.step.clone()), duration_s: r.duration_s, idle_s: r.idle_s, saturated_s: r.saturated_s, iowait_avg: r.iowait_avg }
    }
}

impl From<&RunProfile> for CiRun {
    fn from(p: &RunProfile) -> Self {
        CiRun {
            run_id: p.run.clone(),
            workflow: Some(p.workflow.clone()),
            wall_s: Some(p.wall_s),
            runner_s: Some(p.runner_s),
            peak_jobs: Some(p.peak_jobs),
            avg_jobs: Some(p.avg_jobs),
            queue_s_total: Some(p.queue_s_total),
            queue_s_max: Some(p.queue_s_max),
            jobs: Some(p.jobs),
            critical_path_job: Some(p.critical_path_job.clone()),
            critical_path_s: Some(p.critical_path_s),
            parallel_efficiency: Some(p.parallel_efficiency),
            baseline_run_id: None,
            suggestion: None,
        }
    }
}

/// One job of a CI run (`CI_JOB`): how long it ran and how long it waited for a runner.
#[derive(Debug, Clone, PartialEq)]
pub struct JobRow {
    pub run: String,
    pub sha: String,
    pub ts: i64,
    pub kind: String,
    pub job: String,
    pub secs: i64,
    pub queued: i64,
    pub conclusion: Option<String>,
    pub started: Option<i64>,
    pub group_key: Option<String>,
    pub step: Option<String>,
    pub excerpt: Option<String>,
    /// Seconds from the job's creation to its start (`None` when it never started) and the runner that ran it.
    pub queued_s: Option<i64>,
    pub runner: Option<String>,
}

/// Writes jobs to the typed `CI_JOB` table of the job's local database (the report job merges it); a job already there for the run is kept once.
/// `false` comes back, and nothing is written, when there is no local database.
pub fn record_jobs_local(jobs: &[JobRow]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_jobs_at(&path, jobs).map(|()| true)
}

/// Writes jobs to `CI_JOB` of the ledger file at `path`.
pub fn record_jobs_at(path: &Path, jobs: &[JobRow]) -> Result<(), String> {
    let rows: Vec<CiJob> = jobs.iter().map(CiJob::from).collect();
    ledger_store::with_store(path, async |store| store.record_jobs(&rows).await)
}

impl From<CiJob> for JobRow {
    fn from(j: CiJob) -> Self {
        JobRow { run: j.run_id, sha: j.sha, ts: j.ts, kind: j.kind, job: j.job, secs: j.secs, queued: j.queued, conclusion: j.conclusion, started: j.started, group_key: j.group_key, step: j.step, excerpt: j.excerpt, queued_s: j.queued_s, runner: j.runner }
    }
}

/// The `cold` jobs of the newest `runs` run timestamps of the ledger file at `path`, newest first.
pub fn cold_jobs_at(path: &Path, runs: u64) -> Result<Vec<JobRow>, String> {
    ledger_store::with_store(path, async |store| store.cold_jobs(runs).await).map(|rows| rows.into_iter().map(Into::into).collect())
}

/// The jobs of the ledger file at `path` with a concurrency group that started and were still running at or after `since` (epoch seconds).
pub fn group_jobs_at(path: &Path, since: i64) -> Result<Vec<JobRow>, String> {
    ledger_store::with_store(path, async |store| store.group_jobs(since).await).map(|rows| rows.into_iter().map(Into::into).collect())
}

/// The jobs of one run (every run when `run` is `None`) of the ledger file at `path`.
pub fn jobs_at(path: &Path, run: Option<&str>) -> Result<Vec<JobRow>, String> {
    ledger_store::with_store(path, async |store| store.jobs(run).await).map(|rows| rows.into_iter().map(Into::into).collect())
}

/// One test unit of a stage (`CI_UNIT`): the package, `crate-<crate>` or `crate-<crate>/<group>` the weighted shards deal out, with the interval it ran in. A row
/// is written when the unit starts (`outcome` `running`, no end) and replaced when it ends (`ran` or `hit`, with its milliseconds and end).
pub struct UnitSpan {
    pub run: String,
    pub job: String,
    pub stage: String,
    pub unit: String,
    pub started_ms: i64,
    pub ended_ms: Option<i64>,
    pub ms: Option<i64>,
    pub outcome: String,
}

/// Writes unit spans to the `CI_UNIT` table of the job's local database (never pushed: the report job's merge folds it into the sealed one). A span ends the
/// `running` row of its unit and adds to an ended one; the `running` rows of the stages the spans name that nothing replaced are dropped, since the call that ends a stage's run is the one that
/// wrote them. `false`, and nothing written, without a local database.
pub fn record_units_local(spans: &[UnitSpan]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    let spans: Vec<CiUnit> = spans.iter().map(CiUnit::from).collect();
    ledger_store::with_store(&path, async |store| store.record_unit_spans(&spans).await).map(|()| true)
}

impl From<&UnitSpan> for CiUnit {
    fn from(u: &UnitSpan) -> Self {
        CiUnit { run_id: u.run.clone(), job: u.job.clone(), stage: u.stage.clone(), unit: u.unit.clone(), started_ms: u.started_ms, ended_ms: u.ended_ms, ms: u.ms, outcome: u.outcome.clone() }
    }
}

impl From<CiUnit> for UnitSpan {
    fn from(u: CiUnit) -> Self {
        UnitSpan { run: u.run_id, job: u.job, stage: u.stage, unit: u.unit, started_ms: u.started_ms, ended_ms: u.ended_ms, ms: u.ms, outcome: u.outcome }
    }
}

/// One test of a test binary (`CI_TEST`): `suite` is the binary (`flow`, `lib`) or the vitest file, `basis` how `ms` was got (`serial`: one test at a time, so the time
/// since the previous result is the test's own; `gap`: parallel tests, so it is the time since the previous result and a lower bound for a test that started earlier;
/// `reported`: the runner printed it).
#[derive(Debug, Clone, PartialEq)]
pub struct TestRow {
    pub run: String,
    pub job: String,
    pub stage: String,
    pub unit: String,
    pub suite: String,
    pub test: String,
    pub ms: i64,
    pub outcome: String,
    pub basis: String,
    /// A failed test's message, `file:line` and first stack lines, as its runner printed them.
    pub failure: Option<String>,
    pub location: Option<String>,
    pub stack: Option<String>,
}

/// Writes test rows to `CI_TEST` of the job's local database; a test a stage's second Nx call runs again replaces its row. `false`, and nothing written, without one.
pub fn record_tests_local(rows: &[TestRow]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_tests_at(&path, rows).map(|()| true)
}

/// Writes test rows to `CI_TEST` of the database at `path`, replacing a stored row of the same test.
pub fn record_tests_at(path: &Path, rows: &[TestRow]) -> Result<(), String> {
    let rows: Vec<CiTest> = rows
        .iter()
        .map(|t| CiTest {
            run_id: t.run.clone(), job: t.job.clone(), stage: t.stage.clone(), unit: t.unit.clone(), suite: t.suite.clone(), test: t.test.clone(), ms: t.ms, outcome: t.outcome.clone(),
            basis: t.basis.clone(), failure: t.failure.clone(), location: t.location.clone(), stack: t.stack.clone(),
        })
        .collect();
    ledger_store::with_store(path, async |store| store.replace_tests(&rows).await)
}

/// Writes a test's steps (`CI_TEST_STEP`) to the job's local database, replacing the steps a test had. `false`, and nothing written, without one.
pub fn record_test_steps_local(steps: &[CiTestStep]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    ledger_store::with_store(&path, async |store| store.replace_test_steps(steps).await).map(|()| true)
}

/// Writes what each test binary counted (`CI_TEST_TOTAL`) to the job's local database. `false`, and nothing written, without one.
pub fn record_test_totals_local(totals: &[CiTestTotal]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_test_totals_at(&path, totals).map(|()| true)
}

pub fn record_test_totals_at(path: &Path, totals: &[CiTestTotal]) -> Result<(), String> {
    ledger_store::with_store(path, async |store| store.replace_test_totals(totals).await)
}

/// The `(unit, suite, test)` of each failed test row the job-local database holds for a stage: a retry that passes in under the row threshold replaces it.
pub fn failed_tests_local(run: &str, job: &str, stage: &str) -> Vec<(String, String, String)> {
    let Some(path) = local_path().filter(|p| p.exists()) else { return Vec::new() };
    let tests = ledger_store::with_store(&path, async |store| store.failed_tests(run, job, stage).await).unwrap_or_default();
    tests.into_iter().map(|t| (t.unit, t.suite, t.test)).collect()
}

/// Drops the `running` rows of a stage of a job: the run ended and left no task to replace them.
pub fn clear_running_units(run: &str, job: &str, stage: &str) -> Result<(), String> {
    let Some(path) = local_path().filter(|p| p.exists()) else { return Ok(()) };
    ledger_store::with_store(&path, async |store| store.clear_running_units(run, job, stage).await)
}

/// Every unit row of the database at `path` (a job's local file or an unsealed copy of the shared one), for the run `run` when given.
pub fn units_of(path: &Path, run: Option<&str>) -> Result<Vec<UnitSpan>, String> {
    ledger_store::with_store(path, async |store| store.units(run).await).map(|rows| rows.into_iter().map(Into::into).collect())
}

/// The units of the database at `path` that have not ended: what a job is running now.
pub fn running_units_of(path: &Path) -> Result<Vec<UnitSpan>, String> {
    ledger_store::with_store(path, async |store| store.running_units().await).map(|rows| rows.into_iter().map(Into::into).collect())
}

/// The tasks of the job-local database at `path` (the job's own `CI_TASK`).
pub fn tasks_of(path: &Path) -> Result<Vec<LedgerTask>, String> {
    tasks_in(path, None, None)
}

/// One restore or save of one cache layer (`CI_CACHE_EVENT`): what was asked for, what matched, how big and how long, and how it ended. `outcome` is `ok`,
/// `miss`, `timeout`, `error` or `skipped`, `reason` the text a failure or a skipped save carries; the lineage is the workflow, the stage and its shard.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CacheEvent {
    pub run: String,
    pub ts: i64,
    pub attempt: String,
    pub workflow: String,
    pub job: String,
    pub stage: String,
    pub shard: String,
    pub layer: String,
    pub phase: String,
    pub key_requested: Option<String>,
    pub key_matched: Option<String>,
    pub match_kind: String,
    pub size_bytes: Option<i64>,
    pub duration_ms: Option<i64>,
    pub outcome: String,
    pub reason: Option<String>,
    pub entries: Option<i64>,
    pub db_rows: Option<i64>,
    pub wal_bytes: Option<i64>,
}

impl From<&CacheEvent> for CiCacheEvent {
    fn from(e: &CacheEvent) -> Self {
        CiCacheEvent {
            run_id: e.run.clone(),
            ts: e.ts,
            attempt: Some(e.attempt.clone()),
            workflow: Some(e.workflow.clone()),
            job: e.job.clone(),
            stage: e.stage.clone(),
            shard: e.shard.clone(),
            layer: e.layer.clone(),
            phase: e.phase.clone(),
            key_requested: e.key_requested.clone(),
            key_matched: e.key_matched.clone(),
            match_kind: e.match_kind.clone(),
            size_bytes: e.size_bytes,
            duration_ms: e.duration_ms,
            outcome: e.outcome.clone(),
            reason: e.reason.clone(),
            entries: e.entries,
            db_rows: e.db_rows,
            wal_bytes: e.wal_bytes,
        }
    }
}

impl From<CiCacheEvent> for CacheEvent {
    fn from(e: CiCacheEvent) -> Self {
        CacheEvent {
            run: e.run_id,
            ts: e.ts,
            attempt: e.attempt.unwrap_or_default(),
            workflow: e.workflow.unwrap_or_default(),
            job: e.job,
            stage: e.stage,
            shard: e.shard,
            layer: e.layer,
            phase: e.phase,
            key_requested: e.key_requested,
            key_matched: e.key_matched,
            match_kind: e.match_kind,
            size_bytes: e.size_bytes,
            duration_ms: e.duration_ms,
            outcome: e.outcome,
            reason: e.reason,
            entries: e.entries,
            db_rows: e.db_rows,
            wal_bytes: e.wal_bytes,
        }
    }
}

/// Writes cache events to the job's local database (the report job merges it); `false`, and nothing written, without one.
pub fn record_cache_events_local(events: &[CacheEvent]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    let report = CiReport { cache_events: events.iter().map(CiCacheEvent::from).collect(), ..CiReport::default() };
    ledger_store::with_store(&path, async |store| store.write(&report).await).map(|()| true)
}

/// The cache events of the database file at `path` (a job's local database, or the merged one), oldest first; `run` narrows them to one run.
pub fn cache_events_of(path: &Path, run: Option<&str>) -> Result<Vec<CacheEvent>, String> {
    ledger_store::with_store(path, async |store| store.cache_events(run).await).map(|rows| rows.into_iter().map(Into::into).collect())
}

/// Opens the database file at `path` with the ledger tables made (the typed ones a reader needs), for the verbs that classify what the jobs recorded.
pub fn open_ledger(path: &Path) -> Result<Connection, String> {
    ledger_store::open_raw(path)
}

/// One job's runner samples boiled down (`CI_JOB`'s sampler columns): what the machine did while the job ran.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JobResources {
    pub run: String,
    pub job: String,
    pub workflow: String,
    pub runner: String,
    pub cores: i64,
    pub samples: i64,
    pub cpu_avg: f64,
    pub cpu_p95: f64,
    pub cpu_max: f64,
    pub iowait_avg: f64,
    pub mem_avg_mb: f64,
    pub mem_peak_mb: f64,
    pub mem_total_mb: f64,
    pub swap_peak_mb: f64,
    pub load1_max: f64,
    pub psi_cpu_max: f64,
    pub psi_mem_max: f64,
    pub psi_io_max: f64,
    pub read_mb: f64,
    pub write_mb: f64,
    pub duration_s: f64,
    pub idle_s: f64,
    pub saturated_s: f64,
}

pub fn record_job_resources_local(rows: &[JobResources]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_job_resources_at(&path, rows).map(|()| true)
}

pub fn record_job_resources_at(path: &Path, rows: &[JobResources]) -> Result<(), String> {
    let rows: Vec<CiJobResources> = rows.iter().map(CiJobResources::from).collect();
    ledger_store::with_store(path, async |store| store.set_job_resources(&rows).await)
}

/// One Nx task that ran, with what the job's samples say about its interval (the resource columns of its `CI_TASK` row); the sample columns are null when no sample overlaps it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TaskResources {
    pub run: String,
    pub job: String,
    pub task: String,
    pub hash: String,
    pub started: i64,
    pub ended: i64,
    pub seconds: f64,
    pub cpu_s: f64,
    pub cores_used: f64,
    pub concurrent: i64,
    pub cpu_avg: Option<f64>,
    pub mem_peak_mb: Option<f64>,
}

/// Completes the task rows of the ledger file at `path` with what the samples say; a task the file does not hold is skipped.
pub fn record_task_resources_at(path: &Path, rows: &[TaskResources]) -> Result<(), String> {
    let rows: Vec<CiTaskResources> =
        rows.iter().map(|r| CiTaskResources { run_id: r.run.clone(), task: r.task.clone(), hash: r.hash.clone(), cores_used: r.cores_used, concurrent: r.concurrent, cpu_avg: r.cpu_avg, mem_peak_mb: r.mem_peak_mb }).collect();
    ledger_store::with_store(path, async |store| store.set_task_resources(&rows).await)
}

/// Stores the reasons the tasks of the ledger file at `path` ran instead of replaying.
pub fn record_miss_reasons_at(path: &Path, rows: &[CiMissReason]) -> Result<(), String> {
    ledger_store::with_store(path, async |store| store.set_miss_reasons(rows).await)
}

/// One step of one job (`CI_STEP`): the fixed per-runner overhead (checkout, toolchain, cache restore) is the sum of the setup steps.
#[derive(Debug, Clone, PartialEq)]
pub struct StepRow {
    pub run: String,
    pub job: String,
    pub step_no: i64,
    pub step: String,
    pub started: Option<i64>,
    pub completed: Option<i64>,
    pub duration_s: Option<i64>,
    pub conclusion: Option<String>,
}

pub fn record_steps_local(rows: &[StepRow]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_steps_at(&path, rows).map(|()| true)
}

pub fn record_steps_at(path: &Path, rows: &[StepRow]) -> Result<(), String> {
    let rows: Vec<CiStep> = rows.iter().map(CiStep::from).collect();
    ledger_store::with_store(path, async |store| store.record_steps(&rows).await)
}

/// One categorized command or composite sub-step of a CI job (`CI_COMMAND`): tracks exact commands with `(category, subcategory)` for every run.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandRow {
    pub run: String,
    pub job: String,
    pub step_no: i64,
    pub seq: i64,
    pub parent_step: String,
    pub command: String,
    pub category: String,
    pub subcategory: String,
    pub source: String,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    pub duration_ms: i64,
    pub outcome: Option<String>,
}

pub fn record_commands_local(rows: &[CommandRow]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_commands_at(&path, rows).map(|()| true)
}

pub fn record_commands_at(path: &Path, rows: &[CommandRow]) -> Result<(), String> {
    let rows: Vec<CiCommand> = rows.iter().map(CiCommand::from).collect();
    ledger_store::with_store(path, async |store| store.record_commands(&rows).await)
}

/// What the machine did during one step of one job (`CI_STEP`'s sampler columns): the job's samples laid over the step's interval. `job` is the job's name as `CI_STEP` has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepResources {
    pub run: String,
    pub job: String,
    pub step_no: i64,
    pub step: String,
    pub duration_s: f64,
    pub idle_s: f64,
    pub saturated_s: f64,
    pub iowait_avg: f64,
}

pub fn record_step_resources_local(rows: &[StepResources]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_step_resources_at(&path, rows).map(|()| true)
}

pub fn record_step_resources_at(path: &Path, rows: &[StepResources]) -> Result<(), String> {
    let rows: Vec<CiStepResources> = rows.iter().map(CiStepResources::from).collect();
    ledger_store::with_store(path, async |store| store.set_step_resources(&rows).await)
}

/// The steps of `run` the job-local database holds (`CI_STEP`, kept by `wf ci timings`); empty outside a job with one.
pub fn steps_local(run: &str) -> Result<Vec<StepRow>, String> {
    let Some(path) = local_path().filter(|p| p.is_file()) else { return Ok(Vec::new()) };
    ledger_store::with_store(&path, async |store| store.steps(run).await).map(|rows| rows.into_iter().map(StepRow::from).collect())
}

/// One run's parallelism (`CI_RUN`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunProfile {
    pub run: String,
    pub workflow: String,
    pub wall_s: f64,
    pub runner_s: f64,
    pub peak_jobs: i64,
    pub avg_jobs: f64,
    pub queue_s_total: f64,
    pub queue_s_max: f64,
    pub jobs: i64,
    pub critical_path_job: String,
    pub critical_path_s: f64,
    pub parallel_efficiency: f64,
}

pub fn record_run_profile_local(row: &RunProfile) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    record_run_profile_at(&path, row).map(|()| true)
}

pub fn record_run_profile_at(path: &Path, row: &RunProfile) -> Result<(), String> {
    let run = CiRun::from(row);
    ledger_store::with_store(path, async |store| store.record_run(&run).await)
}

/// Sets the suggestion of a stored run (`CI_RUN.suggestion`) in the ledger file at `path`; a run that has one keeps it.
pub fn record_run_suggestion_at(path: &Path, run: &str, baseline_run: &str, suggestion: &str) -> Result<(), String> {
    ledger_store::with_store(path, async |store| store.set_run_suggestion(run, baseline_run, suggestion).await)
}

/// One reading of the account's runners (`CI_CONCURRENCY`): jobs in progress (`busy`) and queued of one workflow, or of all (`workflow` = `all`), against the cap.
#[derive(Debug, Clone, PartialEq)]
pub struct ConcurrencyRow {
    pub ts: i64,
    pub run: String,
    pub phase: String,
    pub workflow: String,
    pub busy: i64,
    pub queued: i64,
    pub runs_active: i64,
    pub cap: i64,
    pub headroom: i64,
}

/// The readings of `CI_CONCURRENCY` in a database file (the plan job's rows, shipped as an artifact), oldest first.
pub fn concurrency_of(path: &Path) -> Result<Vec<ConcurrencyRow>, String> {
    ledger_store::with_store(path, async |store| store.concurrency().await)
        .map(|rows| rows.into_iter().map(|r| ConcurrencyRow { ts: r.ts, run: r.run_id, phase: r.phase, workflow: r.workflow, busy: r.busy, queued: r.queued, runs_active: r.runs_active, cap: r.cap, headroom: r.headroom }).collect())
}

pub fn record_concurrency_local(rows: &[ConcurrencyRow]) -> Result<bool, String> {
    let Some(path) = local_path() else { return Ok(false) };
    let rows: Vec<CiConcurrency> =
        rows.iter().map(|r| CiConcurrency { run_id: r.run.clone(), phase: r.phase.clone(), ts: r.ts, workflow: r.workflow.clone(), busy: r.busy, queued: r.queued, runs_active: r.runs_active, cap: r.cap, headroom: r.headroom }).collect();
    ledger_store::with_store(&path, async |store| store.record_concurrency(&rows).await).map(|()| true)
}

/// Copies every table of `from` into `into`, skipping rows `into` already holds (by primary key). A table `into` lacks is made with
/// `from`'s definition.
pub fn merge(into: &Connection, from: &Path) -> Result<usize, String> {
    // a sealed database made before a column existed gets it now, or the rows that carry it would lose it in the copy below
    ensure_ledger(into)?;
    into.execute("ATTACH DATABASE ?1 AS other", &[Value::from(from.to_string_lossy().into_owned())])?;
    let result = (|| {
        let tables = into.query("SELECT name, sql FROM other.sqlite_master WHERE type = 'table'")?;
        let mut copied = 0;
        for table in tables {
            let (Some(name), Some(create)) = (table["name"].as_str(), table["sql"].as_str()) else { continue };
            into.execute_batch(&create.replacen("CREATE TABLE", "CREATE TABLE IF NOT EXISTS", 1))?;
            let columns = |schema: &str| -> Result<Vec<String>, String> {
                let rows = into.query_with("SELECT name FROM pragma_table_info(?1, ?2)", &[Value::from(name), Value::from(schema)])?;
                Ok(rows.iter().filter_map(|r| r["name"].as_str().map(str::to_string)).collect())
            };
            let (theirs, ours) = (columns("other")?, columns("main")?);
            // SQLite column names are case-insensitive: a table made as `RUN_ID` and one made as `run_id` are the same column
            let shared: Vec<String> = theirs.into_iter().filter(|c| ours.iter().any(|o| o.eq_ignore_ascii_case(c))).map(|c| format!("\"{c}\"")).collect();
            if shared.is_empty() {
                continue;
            }
            let list = shared.join(", ");
            copied += into.execute(&format!("INSERT OR IGNORE INTO main.\"{name}\" ({list}) SELECT {list} FROM other.\"{name}\""), &[])? as usize;
        }
        Ok(copied)
    })();
    into.execute("DETACH DATABASE other", &[])?;
    result
}

/// Runs whose rows stay in the sealed database; GitHub refuses a file over 100 MB on the state ref.
pub const KEEP_RUNS: usize = 500;

const RUN_TABLES: [&str; 7] = ["CI_STEP", "CI_COMMAND", "CI_UNIT", "CI_TEST", "CI_CACHE_EVENT", "CI_METRIC", "CI_RUN"];

/// Drops the rows of every run but the newest `keep` (by run id) and compacts the file; returns the runs dropped.
pub fn prune(db: &Connection, keep: usize) -> Result<usize, String> {
    let kept = "SELECT run_id FROM CI_RUN ORDER BY CAST(run_id AS INTEGER) DESC LIMIT ?1";
    let total = db.scalar("SELECT COUNT(*) FROM CI_RUN", &[])?.as_u64().unwrap_or(0) as usize;
    if total <= keep {
        return Ok(0);
    }
    for table in RUN_TABLES {
        let has = db.scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)", &[Value::from(table)])?;
        if has == serde_json::json!(1) {
            db.execute(&format!("DELETE FROM {table} WHERE run_id NOT IN ({kept})"), &[Value::from(keep as i64)])?;
        }
    }
    db.execute_batch("VACUUM")?;
    Ok(total - keep)
}

/// The key `CI_DB_KEY` holds: 32 bytes as 64 hex characters, from the environment or the vault.
pub fn key() -> Result<[u8; 32], String> {
    let values = secrets::load_values(&[KEY]);
    let text = values.get(KEY).cloned().flatten().ok_or_else(|| format!("{KEY} is not set and the vault has none"))?;
    decode_key(&text)
}

pub(crate) fn decode_key(text: &str) -> Result<[u8; 32], String> {
    let bytes = hex::decode(text.trim()).map_err(|_| format!("{KEY} is not hex"))?;
    bytes.try_into().map_err(|_| format!("{KEY} is not 32 bytes"))
}

pub fn seal(key: &[u8; 32], plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    packer.write_all(plain).map_err(|e| e.to_string())?;
    let packed = packer.finish().map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|e| e.to_string())?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let sealed = cipher.encrypt(XNonce::from_slice(&nonce), packed.as_slice()).map_err(|_| "ci database: sealing failed".to_string())?;
    Ok([MAGIC_COMPRESSED, &nonce, &sealed].concat())
}

/// Opens a sealed database of either format: the one sealed plain is still on the state ref until the next merge writes it again.
pub fn unseal(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (body, compressed) = match bytes.strip_prefix(MAGIC_COMPRESSED) {
        Some(body) => (body, true),
        None => (bytes.strip_prefix(MAGIC).ok_or("ci database: not a sealed database")?, false),
    };
    if body.len() < 24 {
        return Err("ci database: the sealed file is cut short".into());
    }
    let (nonce, sealed) = body.split_at(24);
    let opened = XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(nonce), sealed).map_err(|_| format!("ci database: it does not open with {KEY} (another key, or changed)"))?;
    if !compressed {
        return Ok(opened);
    }
    let mut plain = Vec::new();
    flate2::read::ZlibDecoder::new(opened.as_slice()).read_to_end(&mut plain).map_err(|e| format!("ci database: the sealed file does not unpack ({e})"))?;
    Ok(plain)
}

/// A working copy of the shared database: unsealed into a private temporary directory (empty when the state ref has none yet).
pub struct Working {
    _dir: tempfile::TempDir,
    pub path: PathBuf,
    key: [u8; 32],
    original_blob: Option<Option<String>>,
}

impl Working {
    pub fn fetch() -> Result<Working, String> {
        use super::state;
        if let Ok(secret) = std::env::var("WF_CI_PG_SOURCE") {
            let days = std::env::var("WF_CI_PG_DAYS").ok().and_then(|d| d.parse().ok()).unwrap_or(14);
            return super::ci_pg::pull(&secret, days);
        }
        let key = key()?;
        let bytes = state::read_bytes(STATE_PATH)?;
        let original_blob = bytes.as_deref().map(state::blob_id).transpose()?;
        let mut work = Working::from_sealed(key, bytes)?;
        work.original_blob = Some(original_blob);
        Ok(work)
    }

    /// An empty working copy that belongs to no state ref: what a reader fills from the Postgres copy.
    pub fn detached() -> Result<Working, String> {
        Working::from_sealed([0; 32], None)
    }

    pub fn from_sealed(key: [u8; 32], sealed: Option<Vec<u8>>) -> Result<Working, String> {
        let dir = tempfile::Builder::new().prefix("wf-ci-db-").tempdir().map_err(|e| e.to_string())?;
        let path = dir.path().join("ci.sqlite");
        if let Some(bytes) = sealed {
            std::fs::write(&path, unseal(&key, &bytes)?).map_err(|e| e.to_string())?;
        }
        Ok(Working { _dir: dir, path, key, original_blob: None })
    }

    pub fn connect(&self) -> Result<Connection, String> {
        open_at(&self.path)
    }

    /// The working copy, compacted and sealed, as the bytes the state ref keeps.
    pub fn sealed(&self) -> Result<Vec<u8>, String> {
        self.connect()?.execute_batch("VACUUM")?;
        seal(&self.key, &std::fs::read(&self.path).map_err(|e| e.to_string())?)
    }

    pub fn publish(&self, message: &str) -> Result<String, String> {
        let bytes = self.sealed()?;
        match &self.original_blob {
            Some(original) => super::state::replace_blob(STATE_PATH, &bytes, original.as_deref(), message),
            None => super::state::write(&[(STATE_PATH, &bytes)], message),
        }
    }
}

/// Rows of a query as JSON objects, column name to value.
pub fn query(conn: &Connection, statement: &str) -> Result<Vec<Value>, String> {
    conn.query(statement)
}

/// Rows of a query over the ledger file at `path`, whose tables are made first, so the caller's SQL can name any table of the store.
pub fn query_file(path: &Path, statement: &str) -> Result<Vec<Value>, String> {
    ledger_store::with_raw(path, |conn| conn.query(statement))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `WF_CI_DB` is the process's: the tests that set it run one at a time.
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn given_a_database_of_many_like_rows_when_sealed_then_it_is_a_fraction_of_its_size_and_opens_to_the_same_bytes() {
        // Given a database as a merge leaves it: megabytes of rows that repeat each other
        let key = [7u8; 32];
        let plain: Vec<u8> = (0..40_000).flat_map(|i| format!("crate-pipeline cargo-flow passed {} \n", i % 50).into_bytes()).collect();
        // When it is sealed
        let sealed = seal(&key, &plain).unwrap();
        // Then the file the state ref keeps is far smaller, and opens to what went in
        assert!(sealed.len() * 5 < plain.len(), "{} of {}", sealed.len(), plain.len());
        assert_eq!(unseal(&key, &sealed).unwrap(), plain);
    }

    #[test]
    fn given_a_database_sealed_before_compression_when_opened_then_its_bytes_are_read_as_they_were() {
        // Given the file as the state ref holds it today: sealed plain under the first format
        let key = [7u8; 32];
        let nonce = [3u8; 24];
        let body = XChaCha20Poly1305::new((&key).into()).encrypt(XNonce::from_slice(&nonce), b"SQLite format 3".as_slice()).unwrap();
        let old = [MAGIC, &nonce, &body].concat();
        // When it is opened, Then the bytes are the database's
        assert_eq!(unseal(&key, &old).unwrap(), b"SQLite format 3");
    }

    #[test]
    fn given_more_runs_than_the_cap_when_pruned_then_only_the_newest_runs_keep_their_rows() {
        // Given three runs, each with a run row and a step row (ids compare as numbers: 9 is older than 10)
        let dir = tempfile::tempdir().unwrap();
        let conn = Connection::open(&dir.path().join("rows.sqlite")).unwrap();
        conn.execute_batch("CREATE TABLE CI_RUN (run_id TEXT); CREATE TABLE CI_STEP (run_id TEXT);").unwrap();
        for run in ["9", "10", "11"] {
            conn.execute("INSERT INTO CI_RUN VALUES (?1)", &[json!(run)]).unwrap();
            conn.execute("INSERT INTO CI_STEP VALUES (?1)", &[json!(run)]).unwrap();
        }
        // When the database is pruned to two runs
        let dropped = prune(&conn, 2).unwrap();
        // Then run 9 is gone from both tables and 10 and 11 stay
        assert_eq!(dropped, 1);
        assert_eq!(conn.scalar("SELECT group_concat(run_id) FROM (SELECT run_id FROM CI_STEP ORDER BY CAST(run_id AS INTEGER))", &[]).unwrap(), json!("10,11"));
        assert_eq!(conn.scalar("SELECT COUNT(*) FROM CI_RUN", &[]).unwrap(), json!(2));
    }

    #[test]
    fn given_a_sealed_table_with_upper_case_columns_when_a_job_database_with_lower_case_ones_is_merged_then_its_rows_are_kept() {
        // Given the sealed database made its CI_CONCURRENCY with RUN_ID and the job database made it with run_id
        let dir = tempfile::tempdir().unwrap();
        let sealed = Connection::open(&dir.path().join("sealed.sqlite")).unwrap();
        sealed.execute_batch("CREATE TABLE CI_CONCURRENCY (RUN_ID TEXT, BUSY INTEGER);").unwrap();
        let job = dir.path().join("rows.sqlite");
        let theirs = Connection::open(&job).unwrap();
        theirs.execute_batch("CREATE TABLE CI_CONCURRENCY (run_id TEXT, busy INTEGER); INSERT INTO CI_CONCURRENCY VALUES ('7', 3);").unwrap();
        drop(theirs);
        // When the job database is merged
        let merged = merge(&sealed, &job).unwrap();
        // Then its row is in the sealed table instead of the merge failing on an empty column list
        assert_eq!(merged, 1);
        assert_eq!(sealed.scalar("SELECT BUSY FROM CI_CONCURRENCY WHERE RUN_ID = '7'", &[]).unwrap(), json!(3));
    }

    fn task(hash: &str) -> LedgerTask {
        LedgerTask { run: "1".into(), sha: "abc".into(), ts: 10, job: "flow-tests (1/6)".into(), task: "app:test".into(), hash: hash.into(), outcome: "ran".into(), ms: 4200, passed: true, started_ms: 1_000, ended_ms: 5_200, cpu_s: 3.5, ..Default::default() }
    }

    #[test]
    fn given_a_ci_job_database_when_the_same_task_is_recorded_twice_then_it_is_kept_once() {
        let _env = ENV.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("rows.sqlite");
        std::env::set_var("WF_CI_DB", &db);

        let first = record_tasks_local(&[task("h1"), task("h2")]).unwrap();
        let again = record_tasks_local(&[task("h1")]).unwrap();

        std::env::remove_var("WF_CI_DB");
        let conn = Connection::open(&db).unwrap();
        let n = conn.scalar("SELECT COUNT(*) FROM CI_TASK", &[]).unwrap();
        assert!(first && again);
        assert_eq!(n, json!(2));
    }

    #[test]
    fn given_test_results_of_two_job_databases_when_merged_then_the_sealed_one_holds_each_row_once_with_its_columns_and_extra() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, sealed) = (dir.path().join("a.sqlite"), dir.path().join("b.sqlite"), dir.path().join("sealed.sqlite"));
        let same: Map<String, Value> = serde_json::from_str(r#"{"run_id":"r1","verdict":"fail","duration_s":1.5,"custom":"x"}"#).unwrap();
        let other: Map<String, Value> = serde_json::from_str(r#"{"run_id":"r2","verdict":"pass"}"#).unwrap();
        insert_at(&a, "TEST_RESULTS", &same).unwrap();
        insert_at(&b, "TEST_RESULTS", &same).unwrap();
        insert_at(&b, "TEST_RESULTS", &other).unwrap();
        insert_at(&b, "HEALTH_REPORTS", &other).unwrap();

        let into = open_at(&sealed).unwrap();
        merge(&into, &a).unwrap();
        merge(&into, &b).unwrap();

        let merged = into.scalar("SELECT COUNT(*) FROM TEST_RESULTS", &[]).unwrap();
        let reports = into.scalar("SELECT COUNT(*) FROM HEALTH_REPORTS", &[]).unwrap();
        let row = into.query("SELECT VERDICT, DURATION_S, EXTRA FROM TEST_RESULTS WHERE RUN_ID = 'r1'").unwrap();
        assert_eq!((merged, reports), (json!(2), json!(1)));
        assert_eq!(row, [json!({"VERDICT": "fail", "DURATION_S": 1.5, "EXTRA": "{\"custom\":\"x\"}"})]);
    }

    #[test]
    fn given_a_table_that_is_not_a_row_table_when_a_row_is_recorded_then_it_is_refused_and_nothing_is_made() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("rows.sqlite");

        let refused = insert_at(&db, "CI_TASK", &Map::new());

        assert!(refused.unwrap_err().contains("is not one of TEST_RESULTS, WF_USAGE, HEALTH_REPORTS"));
        assert!(!db.exists());
    }

    #[test]
    fn given_gauge_readings_when_they_are_sent_then_the_same_readings_are_rows_of_ci_metric() {
        let _env = ENV.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("rows.sqlite");
        std::env::set_var("WF_CI_DB", &db);
        std::env::set_var("WF_CI_METRICS", "off");
        std::env::set_var("GITHUB_RUN_ID", "4242");

        crate::infrastructure::ci_metrics::Gauges::new().set("ci.job.duration_s", "flow-tests", "1/6", 551.0).set("ci.run.wall_s", "4242", "all", 1900.0).send();

        std::env::remove_var("WF_CI_DB");
        let conn = Connection::open(&db).unwrap();
        let row = conn.query("SELECT COUNT(*) AS n, MAX(RUN_ID) AS run, MAX(VALUE) AS value FROM CI_METRIC").unwrap();
        assert_eq!(row, [json!({"n": 2, "run": "4242", "value": 1900.0})]);
    }

    fn job(run: &str, name: &str, secs: i64) -> JobRow {
        JobRow { run: run.into(), sha: "a".into(), ts: 1, kind: "k".into(), job: name.into(), secs, queued: 0, conclusion: Some("success".into()), started: Some(1), group_key: None, step: None, excerpt: None, queued_s: None, runner: None }
    }

    #[test]
    fn given_a_sealed_database_with_a_job_when_a_job_database_is_merged_then_its_jobs_come_with_their_columns_and_the_stored_one_stays() {
        let _env = ENV.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (sealed, local) = (dir.path().join("sealed.sqlite"), dir.path().join("job.sqlite"));
        std::env::set_var("WF_CI_DB", &sealed);
        record_jobs_local(&[job("1", "j", 5)]).unwrap();
        std::env::set_var("WF_CI_DB", &local);
        record_jobs_local(&[JobRow { conclusion: Some("failure".into()), started: Some(9), group_key: Some("g".into()), step: Some("Flow tests".into()), excerpt: Some("boom".into()), ..job("2", "j", 7) }]).unwrap();
        std::env::remove_var("WF_CI_DB");

        let into = open_at(&sealed).unwrap();
        merge(&into, &local).unwrap();

        let row = into.query("SELECT COUNT(*) AS n, MAX(CONCLUSION) AS conclusion, MAX(EXCERPT) AS excerpt FROM CI_JOB").unwrap();
        assert_eq!(row, [json!({"n": 2, "conclusion": "success", "excerpt": "boom"})]);
    }

    #[test]
    fn given_a_usage_row_when_it_is_recorded_then_its_fields_are_columns_and_unknown_keys_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("rows.sqlite");
        let row: Map<String, Value> = serde_json::from_str(r#"{"command":"ci comment","exit_code":0,"duration_ms":19927,"error":null,"os":"linux","new_field":true}"#).unwrap();

        insert_at(&db, "WF_USAGE", &row).unwrap();
        insert_at(&db, "WF_USAGE", &row).unwrap();

        let conn = Connection::open(&db).unwrap();
        let row = conn.query("SELECT COUNT(*) AS n, MAX(COMMAND) AS command, MAX(DURATION_MS) AS ms, MAX(EXTRA) AS extra FROM WF_USAGE").unwrap();
        assert_eq!(row, [json!({"n": 1, "command": "ci comment", "ms": 19927, "extra": "{\"new_field\":true}"})]);
    }

    #[test]
    fn given_a_job_that_measured_its_runner_when_the_rows_are_recorded_and_merged_then_each_telemetry_table_holds_them_once() {
        let _env = ENV.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (db, sealed) = (dir.path().join("rows.sqlite"), dir.path().join("sealed.sqlite"));
        std::env::set_var("WF_CI_DB", &db);
        let job = JobResources { run: "9".into(), job: "core-tests".into(), workflow: "CI core".into(), runner: "GitHub Actions 7".into(), cores: 4, samples: 12, cpu_p95: 97.0, saturated_s: 35.0, ..Default::default() };
        let task = TaskResources { run: "9".into(), job: "core-tests".into(), task: "app:test".into(), hash: "h".into(), started: 100, ended: 130, seconds: 30.0, cpu_s: 60.0, cores_used: 2.0, concurrent: 2, cpu_avg: Some(55.0), mem_peak_mb: None };
        let step = StepRow { run: "9".into(), job: "core-tests".into(), step_no: 3, step: "Set up job".into(), started: Some(10), completed: Some(14), duration_s: Some(4), conclusion: Some("success".into()) };
        let profile = RunProfile { run: "9".into(), workflow: "CI core".into(), wall_s: 600.0, runner_s: 1800.0, peak_jobs: 4, parallel_efficiency: 0.75, critical_path_job: "plan > core-tests".into(), ..Default::default() };
        let busy = ConcurrencyRow { ts: 5, run: "9".into(), phase: "start".into(), workflow: "all".into(), busy: 17, queued: 3, runs_active: 4, cap: 20, headroom: 3 };

        record_tasks_at(&db, &[LedgerTask { run: "9".into(), job: "core-tests".into(), task: "app:test".into(), hash: "h".into(), outcome: "ran".into(), passed: true, ..Default::default() }]).unwrap();
        let first = (
            record_job_resources_local(std::slice::from_ref(&job)),
            record_task_resources_at(&db, std::slice::from_ref(&task)),
            record_steps_local(std::slice::from_ref(&step)),
            record_run_profile_local(&profile),
            record_concurrency_local(std::slice::from_ref(&busy)),
        );
        let step_resources = StepResources { run: "9".into(), job: "core-tests".into(), step_no: 3, step: "Set up job".into(), duration_s: 4.0, idle_s: 3.5, saturated_s: 0.0, iowait_avg: 1.0 };
        record_step_resources_local(std::slice::from_ref(&step_resources)).unwrap();
        record_job_resources_local(&[job]).unwrap();
        record_steps_local(&[step]).unwrap();
        record_step_resources_local(&[step_resources]).unwrap();
        assert_eq!(steps_local("9").unwrap().iter().map(|s| (s.job.as_str(), s.step_no, s.duration_s)).collect::<Vec<_>>(), [("core-tests", 3, Some(4))]);

        std::env::remove_var("WF_CI_DB");
        let into = open_at(&sealed).unwrap();
        merge(&into, &db).unwrap();
        let count = |t: &str| into.scalar(&format!("SELECT COUNT(*) FROM {t}"), &[]).unwrap().as_i64().unwrap();
        let job_row = into.query("SELECT CPU_P95, SATURATED_S, RUNNER FROM CI_JOB").unwrap();
        let task_row = into.query("SELECT CORES_USED, MEM_PEAK_MB FROM CI_TASK").unwrap();
        let headroom = into.scalar("SELECT HEADROOM FROM CI_CONCURRENCY", &[]).unwrap();
        assert!(matches!(first, (Ok(true), Ok(()), Ok(true), Ok(true), Ok(true))));
        assert_eq!(["CI_JOB", "CI_TASK", "CI_STEP", "CI_RUN", "CI_CONCURRENCY"].map(count), [1, 1, 1, 1, 1]);
        assert_eq!(job_row, [json!({"cpu_p95": 97.0, "saturated_s": 35.0, "runner": "GitHub Actions 7"})]);
        assert_eq!(task_row, [json!({"cores_used": 2.0, "mem_peak_mb": null})]);
        assert_eq!(headroom, json!(3));
    }

    #[test]
    fn given_a_sealed_database_with_a_job_and_a_task_when_a_job_database_is_merged_then_jobs_and_tasks_gain_their_columns() {
        let _env = ENV.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (old, local) = (dir.path().join("old.sqlite"), dir.path().join("job.sqlite"));
        std::env::set_var("WF_CI_DB", &old);
        record_jobs_local(&[job("1", "j", 5)]).unwrap();
        record_tasks_at(&old, &[LedgerTask { run: "1".into(), sha: "a".into(), ts: 1, job: "j".into(), task: "t".into(), hash: "h".into(), outcome: "ran".into(), ms: 5, passed: true, ..Default::default() }]).unwrap();
        std::env::set_var("WF_CI_DB", &local);
        record_jobs_local(&[JobRow { queued: 1, queued_s: Some(4), runner: Some("GitHub Actions 3".into()), ..job("2", "j", 7) }]).unwrap();
        record_tasks_at(&local, &[LedgerTask { run: "2".into(), sha: "b".into(), ts: 2, job: "j".into(), task: "t".into(), hash: "h2".into(), outcome: "ran".into(), ms: 9000, passed: true, started_ms: 1000, ended_ms: 10000, cpu_s: 18.0, ..Default::default() }]).unwrap();
        std::env::remove_var("WF_CI_DB");

        let conn = open_at(&old).unwrap();
        merge(&conn, &local).unwrap();

        let row = conn.query("SELECT COUNT(*) AS n, MAX(QUEUED_S) AS queued_s, MAX(RUNNER) AS runner FROM CI_JOB").unwrap();
        drop(conn);
        let tasks = tasks_of(&old).unwrap();
        assert_eq!(row, [json!({"n": 2, "queued_s": 4, "runner": "GitHub Actions 3"})]);
        assert_eq!(tasks.iter().map(|t| (t.started_ms, t.ended_ms, t.cpu_s)).collect::<Vec<_>>(), [(0, 0, 0.0), (1000, 10000, 18.0)]);
    }

    #[test]
    fn given_command_rows_when_recorded_and_merged_then_categories_and_subcategories_survive() {
        let _env = ENV.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let (db, sealed) = (dir.path().join("rows.sqlite"), dir.path().join("sealed.sqlite"));
        std::env::set_var("WF_CI_DB", &db);
        let cmd = CommandRow {
            run: "12".into(),
            job: "core-tests (1/6)".into(),
            step_no: 3,
            seq: 1,
            parent_step: "Run ./.github/actions/setup-job".into(),
            command: "rustup toolchain install".into(),
            category: "setup".into(),
            subcategory: "toolchain-rust".into(),
            source: "gh-log-group".into(),
            started_ms: Some(1000),
            ended_ms: Some(9500),
            duration_ms: 8500,
            outcome: Some("success".into()),
        };
        assert_eq!(record_commands_local(&[cmd]), Ok(true));
        std::env::remove_var("WF_CI_DB");

        let into = open_at(&sealed).unwrap();
        merge(&into, &db).unwrap();
        let row = into.query("SELECT COMMAND, CATEGORY, SUBCATEGORY, DURATION_MS FROM CI_COMMAND WHERE RUN_ID = '12'").unwrap();
        assert_eq!(row, [json!({"command": "rustup toolchain install", "category": "setup", "subcategory": "toolchain-rust", "duration_ms": 8500})]);
    }
}
