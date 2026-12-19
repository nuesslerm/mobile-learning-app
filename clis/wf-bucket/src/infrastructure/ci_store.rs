//! The shared CI database: one SQLite file, sealed with `CI_DB_KEY`, kept on the state ref (`state`). `ci-report` is its only writer (`push`: the merged
//! runs' rows over the file, rows older than the window pruned); the setup job, the comment and the dashboard only read it (`pull`). The ref keeps one
//! snapshot, so an overlapping run that loses the push fetches again and a lost update is filled by the next run's merge, whose rows live in the job artifacts.
use super::ci_db::{self, Working};
use super::{seal_filter, state};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

/// The sealed database inside the state ref.
pub const FILE: &str = "ci/ci-db.sealed";
/// Days of history the shared file keeps.
pub const DAYS: i64 = 14;
const STALE_S: u64 = 3 * 86_400;

/// How a table's rows age out: `Runs` are the tables keyed by a run of the window, the others carry their own time.
enum Recent {
    Runs(&'static str),
    PerfChild,
    SecondsAt(&'static str),
    MillisAt(&'static str),
}

/// (table, readable name for queries, which rows are recent).
const TABLES: &[(&str, &str, Recent)] = &[
    ("CI_RUN", "runs", Recent::Runs("run_id")),
    ("CI_JOB", "jobs", Recent::Runs("run_id")),
    ("CI_STEP", "steps", Recent::Runs("run_id")),
    ("CI_COMMAND", "commands", Recent::Runs("run_id")),
    ("CI_TASK", "nx_tasks", Recent::Runs("run_id")),
    ("CI_UNIT", "shard_units", Recent::Runs("run_id")),
    ("CI_TEST", "tests", Recent::Runs("run_id")),
    ("CI_TEST_STEP", "test_steps", Recent::Runs("run_id")),
    ("CI_TEST_TOTAL", "test_totals", Recent::Runs("run_id")),
    ("CI_CACHE_EVENT", "cache_events", Recent::Runs("run_id")),
    ("CI_CONCURRENCY", "concurrency_samples", Recent::Runs("run_id")),
    ("CI_METRIC", "run_metrics", Recent::MillisAt("ts")),
    ("PERF_RUN", "perf_runs", Recent::SecondsAt("recorded_at")),
    ("PERF_FRAMES", "perf_frames", Recent::PerfChild),
    ("PERF_PROFILE", "perf_profiles", Recent::PerfChild),
    ("PERF_REGRESSION", "perf_regressions", Recent::PerfChild),
    ("PERF_RESOURCES", "perf_resources", Recent::PerfChild),
    ("PERF_SPAN", "perf_spans", Recent::PerfChild),
    ("TEST_RESULTS", "harness_results", Recent::MillisAt("ts")),
    ("WF_USAGE", "wf_usage", Recent::MillisAt("ts")),
    ("HEALTH_REPORTS", "health_reports", Recent::MillisAt("ts")),
];

/// Tables the shared file never keeps: every command line of every job is 70% of the rows and nothing reads it back.
const DROPPED: &[&str] = &["CI_COMMAND"];

fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn exists(conn: &ci_db::Connection, table: &str) -> Result<bool, String> {
    Ok(conn.scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)", &[json!(table)])? == json!(1))
}

/// The condition that keeps a row of `recent` kind inside the window starting at `cutoff_s` (`keep_runs` and `keep_perf` are `prune`'s temporary tables).
fn keeps(recent: &Recent, cutoff_s: i64) -> String {
    match recent {
        Recent::Runs(col) => format!("{col} IN (SELECT run_id FROM keep_runs)"),
        Recent::PerfChild => "perf_run_id IN (SELECT id FROM keep_perf)".to_string(),
        Recent::SecondsAt(col) => format!("{col} >= {cutoff_s}"),
        Recent::MillisAt(col) => format!("{col} >= {}", cutoff_s * 1000),
    }
}

/// Drops what the shared file does not keep: the dropped tables' rows, and every row older than `days` before the newest job or Nx task. A run is in
/// the window when a job or a task of it is (a seeded run has tasks and no job rows).
pub fn prune(conn: &ci_db::Connection, days: i64) -> Result<(), String> {
    for table in DROPPED.iter().filter(|t| exists(conn, t).unwrap_or(false)) {
        conn.execute_batch(&format!("DELETE FROM {table}"))?;
    }
    // CI_JOB counts seconds and CI_TASK milliseconds
    let sources: Vec<(&str, i64)> = [("CI_JOB", 1), ("CI_TASK", 1000)].into_iter().filter(|(t, _)| exists(conn, t).unwrap_or(false)).collect();
    let newest = sources.iter().filter_map(|(t, unit)| conn.scalar(&format!("SELECT MAX(ts) FROM {t}"), &[]).ok().and_then(|v| v.as_i64()).map(|ts| ts / unit)).max();
    let Some(newest) = newest else { return Ok(()) };
    let cutoff = newest - days * 86_400;
    conn.execute_batch("DROP TABLE IF EXISTS temp.keep_runs; CREATE TEMP TABLE keep_runs (run_id TEXT); DROP TABLE IF EXISTS temp.keep_perf; CREATE TEMP TABLE keep_perf (id TEXT)")?;
    for (table, unit) in &sources {
        conn.execute_batch(&format!("INSERT INTO keep_runs SELECT DISTINCT run_id FROM {table} WHERE ts >= {}", cutoff * unit))?;
    }
    if exists(conn, "PERF_RUN")? {
        conn.execute_batch(&format!("INSERT INTO keep_perf SELECT id FROM PERF_RUN WHERE recorded_at >= {cutoff}"))?;
    }
    for (table, _, recent) in TABLES {
        if DROPPED.contains(table) || !exists(conn, table)? || (matches!(recent, Recent::PerfChild) && !exists(conn, "PERF_RUN")?) {
            continue;
        }
        conn.execute_batch(&format!("DELETE FROM {table} WHERE NOT ({})", keeps(recent, cutoff)))?;
    }
    Ok(())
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
    let conn = work.connect()?;
    prune(&conn, days)?;
    conn.execute_batch("VACUUM")?;
    drop(conn);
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
    let conn = work.connect()?;
    for (table, name, _) in TABLES.iter().filter(|(t, ..)| exists(&conn, t).unwrap_or(false)) {
        conn.execute_batch(&format!("CREATE TEMP VIEW IF NOT EXISTS {name} AS SELECT * FROM {table}"))?;
    }
    conn.query(select)
}

/// Where the dashboard's cost check keeps each provider's verdict, in the shared database.
const BUDGET_TABLE: &str = "CACHE_BUDGET";

/// The providers whose cache traffic is stopped: those the published check says are over, when it is at most three days old (no table, or a stale one, stops nothing).
pub fn stopped_providers() -> Result<Vec<String>, String> {
    let work = pull()?;
    if !exists(&work.connect()?, BUDGET_TABLE)? {
        return Ok(Vec::new());
    }
    let rows = ci_db::query_file(&work.path, &format!("SELECT provider, over, observed_at_s FROM {BUDGET_TABLE}"))?;
    Ok(stopped_in(&rows, now_s()))
}

fn stopped_in(rows: &[Value], now: u64) -> Vec<String> {
    rows.iter()
        .filter(|r| r["over"].as_i64() == Some(1) && r["observed_at_s"].as_u64().is_some_and(|at| now.saturating_sub(at) < STALE_S))
        .filter_map(|r| r["provider"].as_str().map(str::to_string))
        .collect()
}

/// Records each provider's verdict: `over` is whether its billed spend reached the hard stop at `observed_at`. A provider not named keeps its last verdict.
pub fn publish_budget(observed_at: &str, verdicts: &[(String, bool)]) -> Result<(), String> {
    let work = pull()?;
    let conn = work.connect()?;
    conn.execute_batch(&format!("CREATE TABLE IF NOT EXISTS {BUDGET_TABLE} (provider TEXT PRIMARY KEY, over INTEGER NOT NULL, observed_at TEXT NOT NULL, observed_at_s INTEGER NOT NULL)"))?;
    for (name, over) in verdicts {
        conn.execute(
            &format!("INSERT INTO {BUDGET_TABLE} (provider, over, observed_at, observed_at_s) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (provider) DO UPDATE SET over = excluded.over, observed_at = excluded.observed_at, observed_at_s = excluded.observed_at_s"),
            &[json!(name), json!(i64::from(*over)), json!(observed_at), json!(now_s())],
        )?;
    }
    drop(conn);
    push(&work, "ci db: cache budget verdicts").map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> [u8; 32] {
        [7; 32]
    }

    fn filled() -> Working {
        let work = Working::detached().unwrap();
        let job = |run: &str, ts: i64| ci_db::JobRow { run: run.into(), sha: "a".into(), ts, kind: "k".into(), job: "a".into(), secs: 1, queued: 0, conclusion: Some("success".into()), started: Some(ts), group_key: None, step: None, excerpt: None, queued_s: None, runner: None };
        ci_db::record_jobs_at(&work.path, &[job("old", 1000), job("new", 1000 + 20 * 86400)]).unwrap();
        work
    }

    #[test]
    fn given_rows_older_than_the_window_when_sealed_and_opened_then_only_the_recent_runs_come_back() {
        // Given a database with a run 20 days older than the newest
        let work = filled();
        // When it is sealed for the ref and opened again
        let sealed = seal(&key(), &work, 14).unwrap();
        let back = open(&key(), &sealed).unwrap();
        // Then the old run is gone and the new one is kept
        assert_eq!(rows_in(&back, "SELECT run_id FROM jobs").unwrap(), vec![json!({"run_id": "new"})]);
        assert!(seal_filter::is_sealed(&sealed));
    }

    #[test]
    fn given_a_run_with_tasks_and_no_job_rows_when_sealed_then_it_stays_in_the_window() {
        // Given a seeded run that kept Nx tasks only
        let work = Working::detached().unwrap();
        let task = ci_db::LedgerTask { run: "seeded".into(), sha: "a".into(), ts: 5_000_000_000, job: "j".into(), task: "t".into(), hash: "h".into(), outcome: "ran".into(), ms: 1, passed: true, ..Default::default() };
        ci_db::record_tasks_at(&work.path, &[task]).unwrap();
        // When it is sealed and opened
        let back = open(&key(), &seal(&key(), &work, 14).unwrap()).unwrap();
        // Then the run is kept
        assert_eq!(rows_in(&back, "SELECT run_id FROM nx_tasks").unwrap(), vec![json!({"run_id": "seeded"})]);
    }

    #[test]
    fn given_the_wrong_key_when_opened_then_the_failure_names_the_ref() {
        let sealed = seal(&key(), &filled(), 14).unwrap();
        let error = open(&[8; 32], &sealed).err().unwrap();
        assert!(error.contains(state::REF), "{error}");
    }

    #[test]
    fn given_verdicts_when_read_back_then_only_fresh_over_providers_stop() {
        let rows = vec![
            json!({"provider": "azure", "over": 1, "observed_at_s": 1_000_000}),
            json!({"provider": "r2", "over": 0, "observed_at_s": 1_000_000}),
            json!({"provider": "b2", "over": 1, "observed_at_s": 1_000_000 - 4 * 86_400}),
        ];
        assert_eq!(stopped_in(&rows, 1_000_000 + 60), vec!["azure".to_string()]);
        assert!(stopped_in(&[], 5).is_empty());
    }
}
