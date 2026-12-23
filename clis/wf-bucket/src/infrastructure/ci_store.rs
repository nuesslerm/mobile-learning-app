//! The shared CI database: one SQLite file, sealed with `CI_DB_KEY`, kept on the state ref (`state`). `ci-report` is its only writer of run data (`push`: the merged
//! runs' rows over the file, rows older than the window pruned); the setup job, the comment and the dashboard only read it (`pull`). The ref keeps one
//! snapshot, so an overlapping run that loses the push fetches again and a lost update is filled by the next run's merge, whose rows live in the job artifacts.
use super::ci_db::{self, Working};
use super::{frame_history, ledger_store, seal_filter, state};
use ci_store::application::ports::StoreError;
use ci_store::application::store::CiStore;
use ci_store::domain::budget::CacheVerdict;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The sealed database inside the state ref.
pub const FILE: &str = "ci/ci-db.sealed";
/// Days of history the shared file keeps.
pub const DAYS: i64 = 14;
const STALE_S: u64 = 3 * 86_400;

/// (table, the readable name a caller's SELECT uses for it).
const VIEWS: &[(&str, &str)] = &[
    ("CI_RUN", "runs"),
    ("CI_JOB", "jobs"),
    ("CI_STEP", "steps"),
    ("CI_COMMAND", "commands"),
    ("CI_TASK", "nx_tasks"),
    ("CI_UNIT", "shard_units"),
    ("CI_TEST", "tests"),
    ("CI_TEST_STEP", "test_steps"),
    ("CI_TEST_TOTAL", "test_totals"),
    ("CI_CACHE_EVENT", "cache_events"),
    ("CI_CONCURRENCY", "concurrency_samples"),
    ("CI_SAMPLE", "runner_samples"),
    ("CI_METRIC", "run_metrics"),
    ("PERF_RUN", "perf_runs"),
    ("PERF_FRAMES", "perf_frames"),
    ("PERF_PROFILE", "perf_profiles"),
    ("PERF_REGRESSION", "perf_regressions"),
    ("PERF_RESOURCES", "perf_resources"),
    ("PERF_SPAN", "perf_spans"),
    ("TEST_RESULTS", "harness_results"),
    ("WF_USAGE", "wf_usage"),
    ("HEALTH_REPORTS", "health_reports"),
];

fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Seconds of the newest job or Nx task, where the window ends (jobs count seconds, tasks milliseconds).
async fn newest_s(store: &dyn CiStore) -> Result<Option<i64>, StoreError> {
    let job = store.jobs(None).await?.iter().map(|j| j.ts).max();
    // no run is named "", so this is the newest task of every run
    let task = store.previous_run_tasks("").await?.first().map(|t| t.ts / 1000);
    Ok(job.max(task))
}

/// Drops what the shared file does not keep: every command line, every CI row older than `days` before the newest job or Nx task (a run is kept while a job
/// or a task of it is; sampler readings only for the newest runs), and the perf runs recorded before that window.
pub fn prune(path: &Path, days: i64) -> Result<(), String> {
    let newest = ledger_store::with_store(path, async |store| {
        store.prune(days).await?;
        newest_s(store).await
    })?;
    match newest {
        Some(newest) => frame_history::prune_before(path, newest - days * 86_400),
        None => Ok(()),
    }
}

/// A working copy opened from the sealed bytes of the file.
pub fn open(key: &[u8; 32], sealed: &[u8]) -> Result<Working, String> {
    let (plain, reason) = seal_filter::smudge(Some(key), sealed);
    if let Some(reason) = reason {
        return Err(format!("the CI database on {}: {reason}", state::REF));
    }
    let work = Working::detached()?;
    std::fs::write(&work.path, plain).map_err(|e| format!("{}: {e}", work.path.display()))?;
    Ok(work)
}

/// The sealed bytes of the working copy after the window is applied.
pub fn seal(key: &[u8; 32], work: &Working, days: i64) -> Result<Vec<u8>, String> {
    prune(&work.path, days)?;
    // raw-sql: VACUUM hands back the pages the prune freed, so the sealed file holds only the rows kept; no port compacts a file
    work.connect()?.execute_batch("VACUUM")?;
    let plain = std::fs::read(&work.path).map_err(|e| format!("{}: {e}", work.path.display()))?;
    seal_filter::clean(key, &plain)
}

/// The shared database in a private working copy; an empty one when the ref holds none yet (the first run).
pub fn pull() -> Result<Working, String> {
    match state::read_bytes(FILE)? {
        Some(sealed) => open(&ci_db::key()?, &sealed),
        None => Working::detached(),
    }
}

/// Seals the working copy and puts it on the state ref.
pub fn push(work: &Working, message: &str) -> Result<Value, String> {
    let sealed = seal(&ci_db::key()?, work, DAYS)?;
    let commit = state::write(&[(FILE, sealed.as_slice())], message)?;
    Ok(json!({ "ok": true, "ref": state::REF, "file": FILE, "bytes": sealed.len(), "commit": commit }))
}

/// One SELECT over the shared database under the readable table names (`jobs`, `nx_tasks`, ...): what the old Postgres readers asked.
pub fn rows_in(work: &Working, select: &str) -> Result<Vec<Value>, String> {
    frame_history::migrate(&work.path)?;
    ledger_store::with_raw(&work.path, |conn| {
        for (table, name) in VIEWS {
            // raw-sql: the caller's own SELECT names the tables by these views
            conn.execute_batch(&format!("CREATE TEMP VIEW IF NOT EXISTS {name} AS SELECT * FROM {table}"))?;
        }
        conn.query(select)
    })
}

/// The providers whose cache traffic is stopped: those the published check says are over, when it is at most three days old (no verdict, or a stale one, stops nothing).
pub fn stopped_providers() -> Result<Vec<String>, String> {
    let work = pull()?;
    stopped_at(&work.path, now_s())
}

fn stopped_at(path: &Path, now: u64) -> Result<Vec<String>, String> {
    let verdicts = ledger_store::with_store(path, async |store| store.verdicts().await)?;
    let fresh = |v: &CacheVerdict| u64::try_from(v.observed_at_s).is_ok_and(|at| now.saturating_sub(at) < STALE_S);
    Ok(verdicts.into_iter().filter(|v| v.over && fresh(v)).map(|v| v.provider).collect())
}

/// Records each provider's verdict: `over` is whether its billed spend reached the hard stop at `observed_at`. A provider not named keeps its last verdict.
pub fn publish_budget(observed_at: &str, verdicts: &[(String, bool)]) -> Result<(), String> {
    let work = pull()?;
    record_verdicts(&work.path, observed_at, verdicts, now_s())?;
    push(&work, "ci db: cache budget verdicts").map(|_| ())
}

fn record_verdicts(path: &Path, observed_at: &str, verdicts: &[(String, bool)], now: u64) -> Result<(), String> {
    let observed_at_s = i64::try_from(now).unwrap_or(i64::MAX);
    let rows: Vec<CacheVerdict> = verdicts.iter().map(|(provider, over)| CacheVerdict { provider: provider.clone(), over: *over, observed_at: observed_at.to_string(), observed_at_s }).collect();
    ledger_store::with_store(path, async |store| store.publish_verdicts(&rows).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ci_store::domain::records::{CiCommand, CiSample};
    use frame_history::{PerfReport, PerfRun};

    const DAY: i64 = 86_400;
    const NEWEST: i64 = 1000 + 20 * DAY;

    fn key() -> [u8; 32] {
        [7; 32]
    }

    fn job(run: &str, ts: i64) -> ci_db::JobRow {
        ci_db::JobRow { run: run.into(), sha: "a".into(), ts, kind: "k".into(), job: "a".into(), secs: 1, queued: 0, conclusion: Some("success".into()), started: Some(ts), group_key: None, step: None, excerpt: None, queued_s: None, runner: None }
    }

    fn filled() -> Working {
        let work = Working::detached().unwrap();
        ci_db::record_jobs_at(&work.path, &[job("old", 1000), job("new", NEWEST)]).unwrap();
        work
    }

    fn sealed_and_opened(work: &Working) -> Working {
        let sealed = seal(&key(), work, DAYS).unwrap();
        assert!(seal_filter::is_sealed(&sealed));
        open(&key(), &sealed).unwrap()
    }

    fn perf(id: &str, recorded_at: i64) -> PerfReport {
        let run = PerfRun {
            id: id.into(), ci_run_id: String::new(), job: "app-bench".into(), journey: "j".into(), platform: "android".into(), device: "d".into(), skin: None, app_sha: "a".into(), boot_ms: None,
            outcome: "passed".into(), recorded_at, journey_version: 1, source: "ci".into(), profile: "p".into(), build_id: None,
        };
        PerfReport { run, frames: None, profile: vec![], resources: None, spans: vec![] }
    }

    #[test]
    fn given_rows_older_than_the_window_when_sealed_and_opened_then_only_the_recent_runs_come_back() {
        // Given a database with a run 20 days older than the newest
        let work = filled();
        // When it is sealed for the ref and opened again
        let back = sealed_and_opened(&work);
        // Then the old run is gone and the new one is kept
        let runs: Vec<String> = ci_db::jobs_at(&back.path, None).unwrap().into_iter().map(|j| j.run).collect();
        assert_eq!(runs, ["new"]);
    }

    #[test]
    fn given_a_run_with_tasks_and_no_job_rows_when_sealed_then_it_stays_in_the_window() {
        // Given a seeded run that kept Nx tasks only
        let work = Working::detached().unwrap();
        let task = ci_db::LedgerTask { run: "seeded".into(), sha: "a".into(), ts: 5_000_000_000, job: "j".into(), task: "t".into(), hash: "h".into(), outcome: "ran".into(), ms: 1, passed: true, ..Default::default() };
        ci_db::record_tasks_at(&work.path, &[task]).unwrap();
        // When it is sealed and opened
        let back = sealed_and_opened(&work);
        // Then the run is kept
        let runs: Vec<String> = ci_db::tasks_of(&back.path).unwrap().into_iter().map(|t| t.run).collect();
        assert_eq!(runs, ["seeded"]);
    }

    #[test]
    fn given_command_lines_and_runner_samples_when_sealed_then_the_commands_are_dropped_and_the_samples_kept() {
        // Given a recent run with a command line and a sampler reading
        let work = filled();
        let command = CiCommand {
            run_id: "new".into(), job: "a".into(), step_no: 1, seq: 1, parent_step: "Run".into(), command: "cargo test".into(), category: "test".into(), subcategory: "cargo".into(),
            source: "gh-log-group".into(), started_ms: None, ended_ms: None, duration_ms: 5, outcome: None,
        };
        let sample = CiSample {
            run_id: "new".into(), job: "rust-flow 1/29".into(), t: NEWEST, cpu: 91.0, mem_used_mb: 1024.0, mem_total_mb: Some(16_000.0), iowait_pct: None, load1: None, swap_used_mb: None,
            psi_cpu: Some(25.0), psi_mem: None, psi_io: None, procs_running: None, read_kb: None, write_kb: None,
        };
        ledger_store::with_store(&work.path, async |store| {
            store.record_commands(std::slice::from_ref(&command)).await?;
            store.record_samples(std::slice::from_ref(&sample)).await
        })
        .unwrap();
        // When it is sealed and opened
        let back = sealed_and_opened(&work);
        // Then the command line is gone and the reading is kept
        let (commands, samples) = ledger_store::with_store(&back.path, async |store| Ok((store.commands("new").await?, store.samples_of_run("new").await?))).unwrap();
        assert_eq!((commands, samples), (vec![], vec![sample]));
    }

    #[test]
    fn given_perf_runs_on_both_sides_of_the_window_when_sealed_then_only_the_recent_one_stays() {
        // Given jobs whose newest ends the window, a perf run 15 days before it and one a day before it
        let work = filled();
        frame_history::write_new(&work.path, &[perf("old", NEWEST - 15 * DAY), perf("recent", NEWEST - DAY)]).unwrap();
        // When it is sealed and opened
        let back = sealed_and_opened(&work);
        // Then the old perf run is gone and the recent one is kept
        let kept = ["old", "recent"].map(|id| frame_history::report(&back.path, id).unwrap().is_some());
        assert_eq!(kept, [false, true]);
    }

    #[test]
    fn given_the_wrong_key_when_opened_then_the_failure_names_the_ref() {
        let sealed = seal(&key(), &filled(), DAYS).unwrap();
        let error = open(&[8; 32], &sealed).err().unwrap();
        assert!(error.contains(state::REF), "{error}");
    }

    #[test]
    fn given_published_verdicts_when_read_back_then_only_fresh_over_providers_stop() {
        // Given azure over and r2 under now, and b2 over four days ago
        let work = Working::detached().unwrap();
        let now = 1_000_000;
        record_verdicts(&work.path, "t", &[("azure".into(), true), ("r2".into(), false)], now).unwrap();
        record_verdicts(&work.path, "t", &[("b2".into(), true)], now - 4 * 86_400).unwrap();
        // When the stopped providers are read a minute later
        // Then only azure stops
        assert_eq!(stopped_at(&work.path, now + 60).unwrap(), ["azure"]);
        // And when azure is published under again, nothing stops
        record_verdicts(&work.path, "t", &[("azure".into(), false)], now).unwrap();
        assert!(stopped_at(&work.path, now + 60).unwrap().is_empty());
    }

    #[test]
    fn given_runner_samples_when_a_caller_selects_them_by_their_readable_name_then_they_come_back() {
        // Given a stored sampler reading
        let work = Working::detached().unwrap();
        let sample = CiSample {
            run_id: "9".into(), job: "rust-flow 2/29".into(), t: 5, cpu: 12.5, mem_used_mb: 100.0, mem_total_mb: None, iowait_pct: None, load1: None, swap_used_mb: None, psi_cpu: None,
            psi_mem: None, psi_io: None, procs_running: None, read_kb: None, write_kb: None,
        };
        ledger_store::with_store(&work.path, async |store| store.record_samples(&[sample]).await).unwrap();
        // When a caller selects from runner_samples
        let rows = rows_in(&work, "SELECT run_id, job, cpu FROM runner_samples").unwrap();
        // Then the reading comes back
        assert_eq!(rows, [json!({"run_id": "9", "job": "rust-flow 2/29", "cpu": 12.5})]);
    }
}
