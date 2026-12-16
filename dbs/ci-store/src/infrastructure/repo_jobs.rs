use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseBackend, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, Statement, TransactionTrait, Value};

use super::entities::{ci_command, ci_job, ci_run, ci_step};
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports_jobs::{CiJobReader, CiJobWriter};
use crate::domain::jobs::{CiJobResources, CiStepResources};
use crate::domain::records::{CiCommand, CiJob, CiRun, CiStep};

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

/// The job columns the provider's API fills before the sampler's, then the sampler's.
const JOB_FILLED: [&str; 28] = [
    "conclusion", "started", "group_key", "step", "excerpt", "queued_s", "runner", "workflow", "cores", "samples", "cpu_avg", "cpu_p95", "cpu_max", "iowait_avg", "mem_avg_mb", "mem_peak_mb", "mem_total_mb", "swap_peak_mb",
    "load1_max", "psi_cpu_max", "psi_mem_max", "psi_io_max", "read_mb", "write_mb", "duration_s", "idle_s", "saturated_s", "",
];
const JOB_REQUIRED: [&str; 5] = ["sha", "ts", "kind", "secs", "queued"];
const JOB_SAMPLED: [&str; 21] = [
    "workflow", "runner", "cores", "samples", "cpu_avg", "cpu_p95", "cpu_max", "iowait_avg", "mem_avg_mb", "mem_peak_mb", "mem_total_mb", "swap_peak_mb", "load1_max", "psi_cpu_max", "psi_mem_max", "psi_io_max", "read_mb", "write_mb",
    "duration_s", "idle_s", "saturated_s",
];
const STEP_FILLED: [&str; 8] = ["step", "started", "completed", "duration_s", "conclusion", "idle_s", "saturated_s", "iowait_avg"];
const RUN_FILLED: [&str; 11] = ["workflow", "wall_s", "runner_s", "peak_jobs", "avg_jobs", "queue_s_total", "queue_s_max", "jobs", "critical_path_job", "critical_path_s", "parallel_efficiency"];
const COMMAND_COLUMNS: [&str; 13] = ["run_id", "job", "step_no", "seq", "parent_step", "command", "category", "subcategory", "source", "started_ms", "ended_ms", "duration_ms", "outcome"];

fn marks(n: usize) -> String {
    vec!["?"; n].join(", ")
}

/// `INSERT ... ON CONFLICT (keys) DO UPDATE` where each of `filled` keeps the stored value and takes the new one only when the stored one is null.
fn fill_upsert(table: &str, columns: &[&str], keys: &[&str], filled: &[&str], required: &[&str]) -> String {
    let fill = filled.iter().filter(|c| !c.is_empty()).map(|c| format!("{c} = COALESCE({table}.{c}, excluded.{c})"));
    // a row the sampler made first holds an empty sha: its required columns are the provider's to set
    let first = required.iter().map(|c| format!("{c} = CASE WHEN {table}.sha = '' THEN excluded.{c} ELSE {table}.{c} END"));
    format!("INSERT INTO {table} ({}) VALUES ({}) ON CONFLICT ({}) DO UPDATE SET {}", columns.join(", "), marks(columns.len()), keys.join(", "), first.chain(fill).collect::<Vec<_>>().join(", "))
}

fn job_values(j: &CiJob) -> Vec<Value> {
    vec![
        j.run_id.clone().into(), j.job.clone().into(), j.area.clone().into(), j.sha.clone().into(), j.ts.into(), j.kind.clone().into(), j.secs.into(), j.queued.into(), j.conclusion.clone().into(), j.started.into(), j.group_key.clone().into(), j.step.clone().into(),
        j.excerpt.clone().into(), j.queued_s.into(), j.runner.clone().into(), j.workflow.clone().into(), j.cores.into(), j.samples.into(), j.cpu_avg.into(), j.cpu_p95.into(), j.cpu_max.into(), j.iowait_avg.into(), j.mem_avg_mb.into(),
        j.mem_peak_mb.into(), j.mem_total_mb.into(), j.swap_peak_mb.into(), j.load1_max.into(), j.psi_cpu_max.into(), j.psi_mem_max.into(), j.psi_io_max.into(), j.read_mb.into(), j.write_mb.into(), j.duration_s.into(), j.idle_s.into(),
        j.saturated_s.into(),
    ]
}

fn job_columns() -> Vec<&'static str> {
    ["run_id", "job", "area"].into_iter().chain(JOB_REQUIRED).chain(JOB_FILLED.into_iter().filter(|c| !c.is_empty())).collect()
}

fn run_values(r: &CiRun) -> Vec<Value> {
    vec![
        r.run_id.clone().into(), r.workflow.clone().into(), r.wall_s.into(), r.runner_s.into(), r.peak_jobs.into(), r.avg_jobs.into(), r.queue_s_total.into(), r.queue_s_max.into(), r.jobs.into(), r.critical_path_job.clone().into(),
        r.critical_path_s.into(), r.parallel_efficiency.into(),
    ]
}

impl SqliteCiStore {
    async fn run_each(&self, statement: &str, rows: Vec<Vec<Value>>) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for values in rows {
            tx.execute_raw(Statement::from_sql_and_values(DatabaseBackend::Sqlite, statement, values)).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl CiJobWriter for SqliteCiStore {
    async fn record_jobs(&self, jobs: &[CiJob]) -> Result<(), StoreError> {
        let columns = job_columns();
        let statement = fill_upsert("CI_JOB", &columns, &["run_id", "job", "area"], &JOB_FILLED, &JOB_REQUIRED);
        self.run_each(&statement, jobs.iter().map(job_values).collect()).await
    }

    async fn set_job_resources(&self, rows: &[CiJobResources]) -> Result<(), StoreError> {
        let columns: Vec<&str> = ["run_id", "job", "area"].into_iter().chain(JOB_REQUIRED).chain(JOB_SAMPLED).collect();
        let sampled = JOB_SAMPLED.iter().map(|c| format!("{c} = COALESCE(excluded.{c}, CI_JOB.{c})")).collect::<Vec<_>>().join(", ");
        let statement = format!("INSERT INTO CI_JOB ({}) VALUES (?, ?, ?, '', 0, '', 0, 0, {}) ON CONFLICT (run_id, job, area) DO UPDATE SET {sampled}", columns.join(", "), marks(JOB_SAMPLED.len()));
        let values = rows.iter().map(|r| {
            vec![
                r.run_id.clone().into(), r.job.clone().into(), r.area.clone().into(), r.workflow.clone().into(), r.runner.clone().into(), r.cores.into(), r.samples.into(), r.cpu_avg.into(), r.cpu_p95.into(), r.cpu_max.into(), r.iowait_avg.into(),
                r.mem_avg_mb.into(), r.mem_peak_mb.into(), r.mem_total_mb.into(), r.swap_peak_mb.into(), r.load1_max.into(), r.psi_cpu_max.into(), r.psi_mem_max.into(), r.psi_io_max.into(), r.read_mb.into(), r.write_mb.into(),
                r.duration_s.into(), r.idle_s.into(), r.saturated_s.into(),
            ]
        }).collect();
        self.run_each(&statement, values).await
    }

    async fn record_steps(&self, steps: &[CiStep]) -> Result<(), StoreError> {
        let columns: Vec<&str> = ["run_id", "job", "step_no"].into_iter().chain(STEP_FILLED).collect();
        let statement = fill_upsert("CI_STEP", &columns, &["run_id", "job", "step_no"], &STEP_FILLED, &[]);
        let values = steps.iter().map(|s| {
            vec![
                s.run_id.clone().into(), s.job.clone().into(), s.step_no.into(), s.step.clone().into(), s.started.into(), s.completed.into(), s.duration_s.into(), s.conclusion.clone().into(), s.idle_s.into(), s.saturated_s.into(),
                s.iowait_avg.into(),
            ]
        }).collect();
        self.run_each(&statement, values).await
    }

    async fn set_step_resources(&self, rows: &[CiStepResources]) -> Result<(), StoreError> {
        let statement = "INSERT INTO CI_STEP (run_id, job, step_no, step, duration_s, idle_s, saturated_s, iowait_avg) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (run_id, job, step_no) DO UPDATE SET step = COALESCE(CI_STEP.step, excluded.step), \
             duration_s = COALESCE(CI_STEP.duration_s, excluded.duration_s), idle_s = excluded.idle_s, saturated_s = excluded.saturated_s, iowait_avg = excluded.iowait_avg";
        let values = rows.iter().map(|r| vec![r.run_id.clone().into(), r.job.clone().into(), r.step_no.into(), r.step.clone().into(), r.duration_s.into(), r.idle_s.into(), r.saturated_s.into(), r.iowait_avg.into()]).collect();
        self.run_each(statement, values).await
    }

    async fn record_commands(&self, commands: &[CiCommand]) -> Result<(), StoreError> {
        let statement = format!("INSERT OR REPLACE INTO CI_COMMAND ({}) VALUES ({})", COMMAND_COLUMNS.join(", "), marks(COMMAND_COLUMNS.len()));
        let values = commands.iter().map(|c| {
            vec![
                c.run_id.clone().into(), c.job.clone().into(), c.step_no.into(), c.seq.into(), c.parent_step.clone().into(), c.command.clone().into(), c.category.clone().into(), c.subcategory.clone().into(), c.source.clone().into(),
                c.started_ms.into(), c.ended_ms.into(), c.duration_ms.into(), c.outcome.clone().into(),
            ]
        }).collect();
        self.run_each(&statement, values).await
    }

    async fn record_run(&self, run: &CiRun) -> Result<(), StoreError> {
        let columns: Vec<&str> = ["run_id"].into_iter().chain(RUN_FILLED).collect();
        let statement = fill_upsert("CI_RUN", &columns, &["run_id"], &RUN_FILLED, &[]);
        self.run_each(&statement, vec![run_values(run)]).await
    }

    async fn set_run_suggestion(&self, run_id: &str, baseline_run_id: &str, suggestion: &str) -> Result<(), StoreError> {
        let statement = "UPDATE CI_RUN SET baseline_run_id = ?, suggestion = ? WHERE run_id = ? AND suggestion IS NULL";
        self.run_each(statement, vec![vec![baseline_run_id.into(), suggestion.into(), run_id.into()]]).await
    }
}

#[async_trait::async_trait]
impl CiJobReader for SqliteCiStore {
    async fn jobs(&self, run_id: Option<&str>) -> Result<Vec<CiJob>, StoreError> {
        let mut query = ci_job::Entity::find().order_by_asc(ci_job::Column::RunId).order_by_asc(ci_job::Column::Job);
        if let Some(run_id) = run_id {
            query = query.filter(ci_job::Column::RunId.eq(run_id));
        }
        Ok(query.all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }

    async fn cold_jobs(&self, runs: u64) -> Result<Vec<CiJob>, StoreError> {
        let stamps: Vec<i64> = ci_job::Entity::find().select_only().column(ci_job::Column::Ts).distinct().filter(ci_job::Column::Kind.eq("cold")).order_by_desc(ci_job::Column::Ts).limit(runs).into_tuple().all(&self.db).await.map_err(backend)?;
        let rows = ci_job::Entity::find().filter(ci_job::Column::Kind.eq("cold")).filter(ci_job::Column::Ts.is_in(stamps)).order_by_desc(ci_job::Column::Ts).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn group_jobs(&self, since: i64) -> Result<Vec<CiJob>, StoreError> {
        let rows = ci_job::Entity::find().filter(ci_job::Column::GroupKey.is_not_null()).filter(ci_job::Column::Started.gt(0)).order_by_asc(ci_job::Column::RunId).order_by_asc(ci_job::Column::Job).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().filter(|j| j.started.unwrap_or(0) + j.secs >= since).map(Into::into).collect())
    }

    async fn steps(&self, run_id: &str) -> Result<Vec<CiStep>, StoreError> {
        let rows = ci_step::Entity::find().filter(ci_step::Column::RunId.eq(run_id)).order_by_asc(ci_step::Column::Job).order_by_asc(ci_step::Column::StepNo).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn commands(&self, run_id: &str) -> Result<Vec<CiCommand>, StoreError> {
        let rows = ci_command::Entity::find()
            .filter(ci_command::Column::RunId.eq(run_id))
            .order_by_asc(ci_command::Column::Job)
            .order_by_asc(ci_command::Column::StepNo)
            .order_by_asc(ci_command::Column::Seq)
            .all(&self.db)
            .await
            .map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn runs(&self) -> Result<Vec<CiRun>, StoreError> {
        Ok(ci_run::Entity::find().order_by_desc(ci_run::Column::RunId).all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::{CiReader, CiReport, CiWriter};

    fn job(run: &str, name: &str) -> CiJob {
        CiJob {
            area: String::new(),
            run_id: run.into(), job: name.into(), sha: "abc".into(), ts: 100, kind: "push".into(), secs: 9, queued: 1, conclusion: Some("success".into()), started: Some(50), group_key: None, step: None, excerpt: None, queued_s: Some(2),
            runner: Some("gh-1".into()), workflow: None, cores: None, samples: None, cpu_avg: None, cpu_p95: None, cpu_max: None, iowait_avg: None, mem_avg_mb: None, mem_peak_mb: None, mem_total_mb: None, swap_peak_mb: None,
            load1_max: None, psi_cpu_max: None, psi_mem_max: None, psi_io_max: None, read_mb: None, write_mb: None, duration_s: None, idle_s: None, saturated_s: None,
        }
    }

    fn resources(run: &str, name: &str) -> CiJobResources {
        CiJobResources { run_id: run.into(), job: name.into(), workflow: Some("ci".into()), runner: Some("sampler-7".into()), cores: Some(4), cpu_p95: Some(97.0), saturated_s: Some(35.0), ..CiJobResources::default() }
    }

    fn step(run: &str, no: i64) -> CiStep {
        CiStep { run_id: run.into(), job: "build".into(), step_no: no, step: Some("checkout".into()), started: Some(1), completed: Some(5), duration_s: Some(4.0), conclusion: Some("success".into()), idle_s: None, saturated_s: None, iowait_avg: None }
    }

    fn step_resources(run: &str, no: i64) -> CiStepResources {
        CiStepResources { run_id: run.into(), job: "build".into(), step_no: no, step: Some("checkout".into()), duration_s: 4.0, idle_s: 3.5, saturated_s: 0.0, iowait_avg: 1.0 }
    }

    async fn memory() -> SqliteCiStore {
        SqliteCiStore::connect("sqlite::memory:").await.unwrap()
    }

    #[tokio::test]
    async fn given_a_job_and_its_resources_when_either_arrives_first_then_the_row_holds_both_once() {
        let store = memory().await;
        store.record_jobs(&[job("1", "a")]).await.unwrap();
        store.set_job_resources(&[resources("1", "a")]).await.unwrap();
        store.set_job_resources(&[resources("2", "b")]).await.unwrap();
        store.record_jobs(&[job("2", "b")]).await.unwrap();
        store.record_jobs(&[job("2", "b")]).await.unwrap();
        let rows = store.jobs(None).await.unwrap();
        let shape = |j: &CiJob| (j.job.clone(), j.sha.clone(), j.secs, j.conclusion.clone(), j.cores, j.cpu_p95, j.runner.clone());
        assert_eq!(rows.iter().map(shape).collect::<Vec<_>>(), [
            ("a".to_string(), "abc".to_string(), 9, Some("success".to_string()), Some(4), Some(97.0), Some("sampler-7".to_string())),
            ("b".to_string(), "abc".to_string(), 9, Some("success".to_string()), Some(4), Some(97.0), Some("sampler-7".to_string())),
        ]);
    }

    #[tokio::test]
    async fn given_a_stored_job_when_the_same_job_is_recorded_with_other_numbers_then_the_first_numbers_stay_and_missing_ones_are_filled() {
        let store = memory().await;
        let mut thin = job("1", "a");
        thin.conclusion = None;
        store.record_jobs(&[thin]).await.unwrap();
        let mut later = job("1", "a");
        later.secs = 999;
        later.conclusion = Some("failure".into());
        store.record_jobs(&[later]).await.unwrap();
        let stored = &store.jobs(Some("1")).await.unwrap()[0];
        assert_eq!((stored.secs, stored.conclusion.as_deref()), (9, Some("failure")));
    }

    #[tokio::test]
    async fn given_steps_and_their_resources_when_written_in_either_order_then_each_step_holds_the_duration_and_the_idle_seconds() {
        let store = memory().await;
        store.record_steps(&[step("1", 1)]).await.unwrap();
        store.set_step_resources(&[step_resources("1", 1), step_resources("1", 2)]).await.unwrap();
        store.record_steps(&[step("1", 1), step("1", 2)]).await.unwrap();
        let rows = store.steps("1").await.unwrap();
        assert_eq!(rows.iter().map(|s| (s.step_no, s.duration_s, s.idle_s, s.conclusion.as_deref())).collect::<Vec<_>>(), [(1, Some(4.0), Some(3.5), Some("success")), (2, Some(4.0), Some(3.5), Some("success"))]);
    }

    #[tokio::test]
    async fn given_a_command_recorded_twice_when_read_then_the_later_row_replaces_it() {
        let store = memory().await;
        let command = |ms: i64| CiCommand { run_id: "1".into(), job: "build".into(), step_no: 3, seq: 1, parent_step: "setup".into(), command: "rustup".into(), category: "setup".into(), subcategory: "toolchain".into(), source: "log".into(), started_ms: None, ended_ms: None, duration_ms: ms, outcome: None };
        store.record_commands(&[command(5)]).await.unwrap();
        store.record_commands(&[command(8)]).await.unwrap();
        assert_eq!(store.report("1").await.unwrap().commands.iter().map(|c| c.duration_ms).collect::<Vec<_>>(), [8]);
        assert!(store.report("2").await.unwrap().commands.is_empty());
    }

    #[tokio::test]
    async fn given_commands_of_two_runs_when_one_run_is_read_then_only_its_commands_come_back_by_job_step_and_sequence() {
        let store = memory().await;
        let command = |run: &str, job: &str, step_no: i64, seq: i64| CiCommand { run_id: run.into(), job: job.into(), step_no, seq, parent_step: "s".into(), command: format!("{job}-{step_no}-{seq}"), category: "c".into(), subcategory: "s".into(), source: "log".into(), started_ms: None, ended_ms: None, duration_ms: 1, outcome: None };
        store.record_commands(&[command("1", "test", 1, 0), command("1", "build", 2, 1), command("1", "build", 2, 0), command("1", "build", 1, 0), command("2", "build", 1, 0)]).await.unwrap();

        let read = store.commands("1").await.unwrap();

        assert_eq!(read.iter().map(|c| c.command.as_str()).collect::<Vec<_>>(), ["build-1-0", "build-2-0", "build-2-1", "test-1-0"]);
    }

    #[tokio::test]
    async fn given_cold_and_pushed_jobs_when_the_newest_cold_runs_are_asked_then_only_those_timestamps_of_cold_jobs_return_newest_first() {
        let store = memory().await;
        let at = |run: &str, ts: i64, kind: &str| CiJob { ts, kind: kind.into(), ..job(run, "flow") };
        store.record_jobs(&[at("1", 1, "cold"), at("2", 2, "cold"), at("3", 3, "cold"), at("4", 4, "push")]).await.unwrap();
        assert_eq!(store.cold_jobs(2).await.unwrap().iter().map(|j| j.run_id.as_str()).collect::<Vec<_>>(), ["3", "2"]);
    }

    #[tokio::test]
    async fn given_grouped_jobs_when_asked_since_a_time_then_only_started_ones_that_held_that_window_return() {
        let store = memory().await;
        let grouped = |run: &str, name: &str, group: Option<&str>, started: i64| CiJob { group_key: group.map(str::to_string), started: Some(started), secs: 30, ..job(run, name) };
        store.record_jobs(&[grouped("1", "a", Some("k"), 500), grouped("1", "b", None, 500), grouped("2", "c", Some("k"), 0), grouped("3", "d", Some("k"), 50), grouped("4", "e", Some("k"), 90)]).await.unwrap();
        assert_eq!(store.group_jobs(100).await.unwrap().iter().map(|j| j.job.as_str()).collect::<Vec<_>>(), ["a", "e"]);
    }

    #[tokio::test]
    async fn given_a_run_when_a_suggestion_is_set_twice_then_the_first_stays_and_the_profile_is_kept() {
        let store = memory().await;
        let run = CiRun { run_id: "5".into(), workflow: Some("ci".into()), wall_s: Some(30.0), runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, baseline_run_id: None, suggestion: None };
        store.record_run(&run).await.unwrap();
        store.record_run(&CiRun { wall_s: Some(99.0), runner_s: Some(60.0), ..run.clone() }).await.unwrap();
        store.set_run_suggestion("5", "4", "compare the shards").await.unwrap();
        store.set_run_suggestion("5", "3", "other").await.unwrap();
        let runs = store.runs().await.unwrap();
        assert_eq!(runs.iter().map(|r| (r.wall_s, r.runner_s, r.baseline_run_id.as_deref(), r.suggestion.as_deref())).collect::<Vec<_>>(), [(Some(30.0), Some(60.0), Some("4"), Some("compare the shards"))]);
    }

    #[tokio::test]
    async fn given_jobs_written_through_the_report_when_read_through_the_job_reader_then_they_match() {
        let store = memory().await;
        store.write(&CiReport { jobs: vec![job("1", "a")], ..CiReport::default() }).await.unwrap();
        assert_eq!(store.jobs(Some("1")).await.unwrap(), [job("1", "a")]);
        assert_eq!(store.report("1").await.unwrap().jobs, [job("1", "a")]);
    }
}
