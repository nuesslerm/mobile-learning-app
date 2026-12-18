//! The Postgres copy of the CI database (Neon, Supabase), the only shared one: `load` writes it, `pull` reads it into a working copy.
//! `wf ci db pg-load --to <SECRET> [--days N]`: copy the table schemas and the newest days of rows of the CI database into a Postgres (Neon, Supabase)
//! under readable table names. The connection URI is the secret `<SECRET>` (the environment first, else the vault). Re-running adds only rows not held.
use serde_json::Value;
use std::process::Command;
use std::time::Duration;
use super::ci_db::{self, Working};

/// (SQLite table, Postgres table, which rows are "recent"). `Runs` are the tables keyed by a run of the last days; the others carry their own time.
enum Recent {
    Runs(&'static str),
    PerfChild,
    SecondsAt(&'static str),
    MillisAt(&'static str),
}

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

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn literal(value: &Value) -> String {
    match value {
        Value::Null => "NULL".into(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => (if *b { "1" } else { "0" }).into(),
        Value::String(s) => format!("'{}'", s.replace('\'', "''")),
        other => format!("'{}'", other.to_string().replace('\'', "''")),
    }
}

fn pg_type(sqlite: &str) -> &'static str {
    match sqlite.to_ascii_uppercase().as_str() {
        "INTEGER" => "bigint",
        "REAL" | "DOUBLE" => "double precision",
        _ => "text",
    }
}

/// `runs` narrows the run-keyed tables to those runs (the delta a merge adds; the report writes a run's `CI_JOB` rows itself, so the window cannot be read off them); empty means every run of the window.
fn recent_filter(recent: &Recent, cutoff_s: i64, runs: &[String]) -> String {
    let runs = if runs.is_empty() {
        format!("(SELECT DISTINCT run_id FROM CI_JOB WHERE ts >= {cutoff_s})")
    } else {
        format!("({})", runs.iter().map(|r| literal(&Value::String(r.clone()))).collect::<Vec<_>>().join(", "))
    };
    match recent {
        Recent::Runs(col) => format!("WHERE {col} IN {runs}"),
        Recent::PerfChild => format!("WHERE perf_run_id IN (SELECT id FROM PERF_RUN WHERE recorded_at >= {cutoff_s})"),
        Recent::SecondsAt(col) => format!("WHERE {col} >= {cutoff_s}"),
        Recent::MillisAt(col) => format!("WHERE {col} >= {}", cutoff_s * 1000),
    }
}

fn script(path: &std::path::Path, days: i64, only: &[String], runs: &[String]) -> Result<(String, Vec<(String, usize)>), String> {
    let selected = || TABLES.iter().filter(|(_, to, _)| only.is_empty() || only.iter().any(|o| o == to));
    let cutoff = if runs.is_empty() && selected().all(|(_, _, recent)| !matches!(recent, Recent::Runs(_))) {
        // no run-keyed table is sent (the shared frame benchmarks): the window runs back from now
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) - days * 86_400
    } else if runs.is_empty() {
        let newest = ci_db::query_file(path, "SELECT MAX(ts) AS m FROM CI_JOB")?.first().and_then(|r| r["m"].as_i64()).ok_or("CI_JOB holds no run")?;
        newest - days * 86_400
    } else {
        // the delta of a merge: time-keyed tables from an hour before the runs' first task or job
        let list = runs.iter().map(|r| literal(&Value::String(r.clone()))).collect::<Vec<_>>().join(", ");
        let first = format!("SELECT MIN(ts) AS m FROM (SELECT ts FROM CI_TASK WHERE run_id IN ({list}) UNION ALL SELECT ts FROM CI_JOB WHERE run_id IN ({list}))");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        // a run whose jobs kept no task or job row (nothing ran) still sends its other rows: the window is the last day, and a row held is kept once
        ci_db::query_file(path, &first)?.first().and_then(|r| r["m"].as_i64()).map_or(now - 86_400, |first| first - 3600)
    };
    let mut sql = String::from("BEGIN;\n");
    let mut counts = Vec::new();
    for (from, to, recent) in selected() {
        let columns = ci_db::query_file(path, &format!("SELECT name, type, pk FROM pragma_table_info('{from}') ORDER BY cid"))?;
        if columns.is_empty() && !runs.is_empty() {
            // a delta only holds the tables the merged files carried; the others were not pulled and have no new rows
            continue;
        }
        if columns.is_empty() {
            return Err(format!("the CI database has no table {from}"));
        }
        let names: Vec<String> = columns.iter().map(|c| c["name"].as_str().unwrap_or_default().to_ascii_lowercase()).collect();
        let mut keys: Vec<(i64, String)> = columns.iter().zip(&names).filter(|(c, _)| c["pk"].as_i64().unwrap_or(0) > 0).map(|(c, n)| (c["pk"].as_i64().unwrap_or(0), n.clone())).collect();
        keys.sort();
        let cols: Vec<String> = columns.iter().zip(&names).map(|(c, n)| format!("{} {}", quote_ident(n), pg_type(c["type"].as_str().unwrap_or("")))).collect();
        let pk = if keys.is_empty() { String::new() } else { format!(", PRIMARY KEY ({})", keys.iter().map(|(_, n)| quote_ident(n)).collect::<Vec<_>>().join(", ")) };
        sql.push_str(&format!("CREATE TABLE IF NOT EXISTS {} ({}{pk});\n", quote_ident(to), cols.join(", ")));
        let rows = ci_db::query_file(path, &format!("SELECT * FROM {from} {}", recent_filter(recent, cutoff, runs)))?;
        let head = format!("INSERT INTO {} ({}) VALUES ", quote_ident(to), names.iter().map(|n| quote_ident(n)).collect::<Vec<_>>().join(", "));
        for chunk in rows.chunks(400) {
            let values: Vec<String> = chunk
                .iter()
                .map(|row| format!("({})", columns.iter().map(|c| literal(&row[c["name"].as_str().unwrap_or_default()])).collect::<Vec<_>>().join(", ")))
                .collect();
            sql.push_str(&format!("{head}{} ON CONFLICT DO NOTHING;\n", values.join(", ")));
        }
        counts.push((to.to_string(), rows.len()));
    }
    sql.push_str("COMMIT;\n");
    Ok((sql, counts))
}

pub fn uri(secret: &str) -> Result<String, String> {
    if let Ok(v) = std::env::var(secret) {
        if !v.is_empty() {
            return Ok(v);
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = Command::new(exe).args(["secret", "get", secret]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("{secret} is neither in the environment nor in the vault"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// What a hung connection may cost a job: psql waits forever on a stalled server unless it is bounded (a `ci-report` step hung 6 minutes on 18 Dec).
const CONNECT_S: &str = "15";
const READ_DEADLINE: Duration = Duration::from_secs(90);
const LOAD_DEADLINE: Duration = Duration::from_secs(180);

/// The rows one SELECT returns from the Postgres whose URI is the secret `secret`, as JSON objects (alias a column in double quotes to keep its case).
pub fn rows(secret: &str, select: &str) -> Result<Vec<Value>, String> {
    // a heavy read can hit the server's statement timeout while its other reads run: once more, then the failure stands
    match query_rows(secret, select) {
        Err(e) if e.contains("statement timeout") || is_dropped_connection(&e) => query_rows(secret, select),
        other => other,
    }
}

fn query_rows(secret: &str, select: &str) -> Result<Vec<Value>, String> {
    let wrapped = format!("SELECT COALESCE(json_agg(t), '[]'::json) FROM ({select}) t");
    let out = waits::output(
        Command::new("psql").args(["--no-psqlrc", "--quiet", "-At", "-v", "ON_ERROR_STOP=1", &uri(secret)?, "-c", &wrapped]).env("PGCONNECT_TIMEOUT", CONNECT_S),
        READ_DEADLINE,
    ).map_err(|e| format!("psql did not answer within {}s: {e}", READ_DEADLINE.as_secs()))?;
    if !out.status.success() {
        return Err(format!("psql failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    match serde_json::from_slice::<Value>(&out.stdout).map_err(|e| format!("psql answered something that is not JSON: {e}"))? {
        Value::Array(rows) => Ok(rows),
        other => Err(format!("psql answered {other}, not rows")),
    }
}

/// Writes the newest `days` days, or only the rows of `runs` when given (what a merge added), to the Postgres of `secret`.
pub fn load(work: &Working, secret: &str, days: i64, only: &[String], runs: &[String]) -> Result<Value, String> {
    let (sql, counts) = script(&work.path, days, only, runs)?;
    // the script adds only rows not held, so a connection the server dropped (18 Dec: "SSL connection has been closed unexpectedly") is tried again
    let policy = waits::Backoff { first: Duration::from_secs(2), longest: Duration::from_secs(6), attempts: 3 };
    let sent = waits::retry("the Postgres accepts the CI rows", policy, || match send(secret, &sql) {
        Err(e) if is_dropped_connection(&e) => Err(e),
        other => Ok(other),
    });
    sent.map_err(|last| last.last)??;
    Ok(serde_json::json!({ "ok": true, "target": secret, "days": days, "rows_sent": counts.iter().map(|(t, n)| (t.clone(), serde_json::json!(n))).collect::<serde_json::Map<_, _>>() }))
}

/// Runs `sql` on the Postgres of `secret`, trying again when the server drops the connection.
pub fn exec(secret: &str, sql: &str) -> Result<(), String> {
    let policy = waits::Backoff { first: Duration::from_secs(2), longest: Duration::from_secs(6), attempts: 3 };
    waits::retry("the Postgres accepts the statement", policy, || match send(secret, sql) {
        Err(e) if is_dropped_connection(&e) => Err(e),
        other => Ok(other),
    }).map_err(|last| last.last)?
}

/// The providers whose cache traffic is stopped: the rows of `cache_budget` that say so and are at most three days old (a missing table, or a stale list, stops nothing).
pub fn stopped_providers(secret: &str) -> Result<Vec<String>, String> {
    let rows = rows(secret, "SELECT provider FROM cache_budget WHERE over AND observed_at::timestamptz > now() - interval '3 days'")?;
    Ok(rows.iter().filter_map(|r| r["provider"].as_str().map(str::to_string)).collect())
}

/// The statement that replaces `cache_budget` with one row per provider: `over` is whether its billed spend reached the hard stop at `observed_at`.
fn budget_sql(observed_at: &str, verdicts: &[(String, bool)]) -> String {
    let values: Vec<String> = verdicts.iter().map(|(p, over)| format!("({}, {over}, {})", literal(&Value::String(p.clone())), literal(&Value::String(observed_at.to_string())))).collect();
    let mut sql = String::from("BEGIN;\nCREATE TABLE IF NOT EXISTS cache_budget (provider text PRIMARY KEY, over boolean NOT NULL, observed_at text NOT NULL);\n");
    if !values.is_empty() {
        sql.push_str(&format!("INSERT INTO cache_budget (provider, over, observed_at) VALUES {} ON CONFLICT (provider) DO UPDATE SET over = EXCLUDED.over, observed_at = EXCLUDED.observed_at;\n", values.join(", ")));
    }
    sql.push_str("COMMIT;\n");
    sql
}

pub fn publish_budget(secret: &str, observed_at: &str, verdicts: &[(String, bool)]) -> Result<(), String> {
    exec(secret, &budget_sql(observed_at, verdicts))
}

fn is_dropped_connection(error: &str) -> bool {
    ["connection to server was lost", "SSL connection has been closed", "server closed the connection", "could not connect", "did not finish within"].iter().any(|m| error.contains(m))
}

fn send(secret: &str, sql: &str) -> Result<(), String> {
    let file = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    std::fs::write(file.path(), sql.as_bytes()).map_err(|e| e.to_string())?;
    let out = waits::output(
        Command::new("psql").args(["--no-psqlrc", "--quiet", "-v", "ON_ERROR_STOP=1", &uri(secret)?, "-f"]).arg(file.path()).env("PGCONNECT_TIMEOUT", CONNECT_S),
        LOAD_DEADLINE,
    ).map_err(|e| format!("psql did not finish within {}s: {e}", LOAD_DEADLINE.as_secs()))?;
    if !out.status.success() {
        return Err(format!("psql failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// The rows of the Postgres table `to` that fall in the newest `days` days, as the same `Recent` rule `load` cuts the SQLite by, written for the Postgres names.
fn pg_filter(recent: &Recent, cutoff_s: i64, run: Option<&str>) -> String {
    match (recent, run) {
        (Recent::Runs(col), Some(run)) => format!("WHERE {col} = {}", literal(&Value::String(run.to_string()))),
        (Recent::Runs(col), None) => format!("WHERE {col} IN (SELECT DISTINCT run_id FROM jobs WHERE ts >= {cutoff_s})"),
        (Recent::PerfChild, _) => format!("WHERE perf_run_id IN (SELECT id FROM perf_runs WHERE recorded_at >= {cutoff_s})"),
        (Recent::SecondsAt(col), _) => format!("WHERE {col} >= {cutoff_s}"),
        (Recent::MillisAt(col), _) => format!("WHERE {col} >= {}", cutoff_s * 1000),
    }
}

/// The column definitions and the recent rows of one Postgres table.
type PulledTable = (Vec<Value>, Vec<Value>);

/// A working copy holding the newest `days` days of the Postgres copy under the tables and names the readers know, so every reader of the CI database works on it unchanged.
pub fn pull(secret: &str, days: i64) -> Result<Working, String> {
    let wanted = std::env::var("WF_CI_PG_TABLES").unwrap_or_default();
    let tables: Vec<&str> = wanted.split(',').filter(|t| !t.is_empty()).collect();
    let run = std::env::var("WF_CI_PG_RUN").ok().filter(|r| !r.is_empty());
    pull_scoped(secret, days, &tables, run.as_deref())
}

/// Pulls only the named SQLite tables (empty means all); `None` keeps every run in the history window.
pub fn pull_scoped(secret: &str, days: i64, wanted: &[&str], run: Option<&str>) -> Result<Working, String> {
    for name in wanted {
        if !TABLES.iter().any(|(from, _, _)| from == name) {
            return Err(format!("unknown CI database table: {name}"));
        }
    }
    let tables: Vec<_> = TABLES.iter().filter(|(from, _, _)| wanted.is_empty() || wanted.contains(from)).collect();
    let work = Working::detached()?;
    ci_db::query_file(&work.path, "SELECT 1")?;
    let newest = rows(secret, "SELECT MAX(ts) AS m FROM jobs")?.first().and_then(|r| r["m"].as_i64()).ok_or("the Postgres copy holds no job")?;
    let cutoff = newest - days * 86_400;
    // one psql round trip pair per table: fetched side by side, since each is mostly connection latency
    let fetched: Vec<Result<PulledTable, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = tables.iter().map(|(_, to, recent)| scope.spawn(move || {
            let columns = rows(secret, &format!("SELECT column_name AS col, data_type AS typ FROM information_schema.columns WHERE table_schema = 'public' AND table_name = '{to}' ORDER BY ordinal_position"))?;
            let data = rows(secret, &format!("SELECT * FROM {} {}", quote_ident(to), pg_filter(recent, cutoff, run)))?;
            Ok((columns, data))
        })).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a Postgres read panicked".into()))).collect()
    });
    let conn = work.connect()?;
    for (def, table) in tables.iter().zip(fetched) {
        let from = def.0;
        let (columns, rows) = table?;
        let defs: Vec<String> = columns.iter().map(|c| format!("{} {}", quote_ident(c["col"].as_str().unwrap_or_default()), match c["typ"].as_str() { Some("bigint") => "INTEGER", Some("double precision") => "REAL", _ => "TEXT" })).collect();
        conn.execute_batch(&format!("CREATE TABLE IF NOT EXISTS {from} ({})", defs.join(", ")))?;
        let Some(first) = rows.first() else { continue };
        let names: Vec<String> = first.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let head = format!("INSERT OR IGNORE INTO {from} ({}) VALUES ", names.iter().map(|n| quote_ident(n)).collect::<Vec<_>>().join(", "));
        for chunk in rows.chunks(400) {
            let values: Vec<String> = chunk.iter().map(|row| format!("({})", names.iter().map(|n| literal(&row[n])).collect::<Vec<_>>().join(", "))).collect();
            conn.execute_batch(&format!("{head}{};", values.join(", ")))?;
        }
    }
    drop(conn);
    Ok(work)
}

#[cfg(test)]
mod tests {
    #[test]
    fn given_verdicts_when_the_budget_is_published_then_each_provider_is_one_upserted_row() {
        // Given Azure over its hard stop and R2 under it
        let sql = super::budget_sql("2026-12-18T10:00:00Z", &[("azure".into(), true), ("r2".into(), false)]);

        // Then one transaction creates the table and upserts a row per provider, quoting the time
        assert!(sql.starts_with("BEGIN;") && sql.trim_end().ends_with("COMMIT;"), "{sql}");
        assert!(sql.contains("('azure', true, '2026-12-18T10:00:00Z'), ('r2', false, '2026-12-18T10:00:00Z')"), "{sql}");
        assert!(sql.contains("ON CONFLICT (provider) DO UPDATE"), "{sql}");
    }

    use super::*;

    #[test]
    fn given_old_and_recent_metric_readings_when_history_is_filtered_then_both_transports_keep_only_the_millisecond_window() {
        // Given final counters recorded in milliseconds on either side of the history boundary
        let work = Working::detached().unwrap();
        let conn = work.connect().unwrap();
        conn.execute_batch("CREATE TABLE readings (ts INTEGER); INSERT INTO readings VALUES (1700000000000), (1700000000999), (1700000001000), (1700000002000);").unwrap();
        let recent = &TABLES.iter().find(|(from, _, _)| *from == "CI_METRIC").unwrap().2;
        // When the SQLite publish and Postgres pull predicates select the same window
        for filter in [recent_filter(recent, 1_700_000_001, &[]), pg_filter(recent, 1_700_000_001, None)] {
            let rows = conn.query(&format!("SELECT ts FROM readings {filter} ORDER BY ts")).unwrap();
            // Then an older reading is not retained merely because its milliseconds exceed epoch seconds
            assert_eq!(rows, vec![serde_json::json!({"ts": 1_700_000_001_000i64}), serde_json::json!({"ts": 1_700_000_002_000i64})]);
        }
    }

    #[test]
    fn given_an_unknown_table_when_scoped_history_is_requested_then_it_fails_before_connecting() {
        let error = pull_scoped("UNUSED_SECRET", 14, &["CI_TSAK"], None).err().unwrap();
        assert_eq!(error, "unknown CI database table: CI_TSAK");
    }

    #[test]
    fn given_a_run_whose_jobs_kept_no_task_or_job_row_when_its_delta_is_scripted_then_it_sends_what_it_holds_and_does_not_need_every_table() {
        // Given a merged database with the ledger tables empty and no perf table, and the run being reported
        let work = Working::detached().unwrap();
        ci_db::ensure_ledger(&work.connect().unwrap()).unwrap();
        // When the delta of that run is scripted
        let script = script(&work.path, 2, &[], &["77".to_string()]);
        // Then it succeeds, and the tables the files did not carry are skipped instead of failing the report job
        assert!(script.is_ok(), "{script:?}");
    }

    #[test]
    fn given_a_value_with_a_quote_when_made_a_literal_then_the_quote_is_doubled() {
        assert_eq!(literal(&serde_json::json!("it's")), "'it''s'");
        assert_eq!(literal(&Value::Null), "NULL");
    }
}
