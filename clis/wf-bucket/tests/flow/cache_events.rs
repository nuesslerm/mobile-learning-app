//! `wf cache event`: every restore and save of a CI cache layer is a row of CI_CACHE_EVENT, and a failed one is shouted (an error annotation, a red summary line,
//! a gauge) without ever failing the job. The verb is entered through the thin `wf-bucket` binary's argv; the job's database is a temp file, the step summary and
//! `GITHUB_ENV` are temp files the runner would own, the metrics source a loopback double.
use crate::support::otlp::{gauges, Gauge};
use crate::support::{last_json, run_wf, MockServer, RunOpts, RunResult};
use wf_bucket::ci_db::{Connection, LedgerTask};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const KEY: &str = "nx-core-tests-1of3-Linux-X64-CI-core-4242-1";

/// A CI job: its own database, step summary and environment file, the lineage variables, and a metrics source.
struct Job {
    dir: tempfile::TempDir,
    source: MockServer,
}

impl Job {
    fn new() -> Job {
        Job { dir: tempfile::tempdir().unwrap(), source: MockServer::start(None) }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn home(&self) -> PathBuf {
        self.path("home")
    }

    /// The job these tests describe. The suite itself runs inside a CI job whose restore exported its own snapshot, stage and key:
    /// left set, `wf cache gate` compares against that job's cache and not the one a test built.
    fn job_env(&self) -> RunOpts {
        RunOpts::default()
            .env("WF_CACHE_RESTORE_FILE", "")
            .env("WF_CACHE_STAGE", "")
            .env("WF_CACHE_RESTORED_KEY", "")
            .env("WF_CI_DB", &self.path("rows.sqlite").display().to_string())
            .env("HOME", &self.home().display().to_string())
            .env("RUNNER_TEMP", &self.path("temp").display().to_string())
            .env("GITHUB_STEP_SUMMARY", &self.path("summary.md").display().to_string())
            .env("GITHUB_RUN_ID", "4242")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("GITHUB_WORKFLOW", "CI core")
            .env("GITHUB_JOB", "core-tests")
            .env("WF_CI_METRICS_BASE", &format!("http://127.0.0.1:{}", self.source.port))
    }

    fn event(&self, args: &[&str]) -> RunResult {
        let mut argv = vec!["cache", "event"];
        argv.extend(args);
        let opts = self.job_env().env("GITHUB_ENV", &self.path("github.env").display().to_string());
        run_wf(&argv, &opts)
    }

    /// The job database's cache events (of one phase when given), each as the named fields.
    fn events(&self, phase: Option<&str>, fields: &[&str]) -> Vec<Value> {
        let events = wf_bucket::ci_db::cache_events_of(&self.path("rows.sqlite"), None).unwrap();
        events
            .iter()
            .filter(|e| phase.is_none_or(|p| e.phase == p))
            .map(|e| {
                let all = json!({
                    "run_id": e.run, "attempt": e.attempt, "workflow": e.workflow, "job": e.job, "stage": e.stage, "shard": e.shard, "layer": e.layer, "phase": e.phase,
                    "key_requested": e.key_requested, "key_matched": e.key_matched, "match_kind": e.match_kind, "outcome": e.outcome, "reason": e.reason, "duration_ms": e.duration_ms,
                    "entries": e.entries, "db_rows": e.db_rows, "timed": e.duration_ms.is_some_and(|ms| ms > 0), "sized": e.size_bytes.is_some_and(|b| b > 0),
                });
                Value::Object(fields.iter().map(|f| (f.to_string(), all[f].clone())).collect())
            })
            .collect()
    }

    /// Records tasks of run 4242 in the job's ledger, as the job's Nx run would.
    fn record_tasks(&self, tasks: &[(&str, &str, &str, bool)]) {
        let rows: Vec<LedgerTask> = tasks
            .iter()
            .map(|(task, hash, outcome, passed)| LedgerTask { run: "4242".into(), sha: "s".into(), ts: 1, job: "core-tests".into(), task: (*task).into(), hash: (*hash).into(), outcome: (*outcome).into(), ms: 5, passed: *passed, ..Default::default() })
            .collect();
        wf_bucket::ci_db::record_tasks_at(&self.path("rows.sqlite"), &rows).unwrap();
    }

    fn gauges(&self) -> Vec<Gauge> {
        gauges(&self.source.requests())
    }

    /// An Nx local cache as a restore leaves it: entries under `~/.nx/ws/cache`, and `cache_outputs` rows in a database beside it.
    fn nx_home(&self, entries: &[&str], db_hashes: &[&str]) {
        let (cache, databases) = (self.home().join(".nx/ws/cache"), self.home().join(".nx/ws/databases"));
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(&databases).unwrap();
        for e in entries {
            std::fs::create_dir_all(cache.join(e)).unwrap();
            std::fs::write(cache.join(e).join("terminalOutput"), "x").unwrap();
        }
        let conn = Connection::open(&databases.join("abc-v3.db")).unwrap();
        conn.execute_batch("CREATE TABLE cache_outputs (hash TEXT PRIMARY KEY, code INTEGER, created_at TEXT)").unwrap();
        for h in db_hashes {
            conn.execute("INSERT INTO cache_outputs VALUES (?1, 0, '2026-11-22 01:00:00')", &[json!(h)]).unwrap();
        }
    }
}

fn has(seen: &[Gauge], metric: &str, scope: &str, name: &str) -> Option<f64> {
    seen.iter().find(|g| g.metric == metric && g.scope == scope && g.name == name).map(|g| g.value)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn given_a_restore_that_failed_when_it_is_recorded_then_the_job_stays_green_and_the_failure_is_an_error_annotation_a_red_summary_line_a_row_and_a_gauge() {
    // Given a CI job whose Nx cache restore step failed with the cache service's own message
    let job = Job::new();

    // When the failure is recorded
    let r = job.event(&["nx", "restore", "--outcome", "error", "--key", KEY, "--stage", "core-tests-1of3", "--reason", "Failed to restore: HTTP 503 from the cache service", "--duration-ms", "2100"]);

    // Then the verb does not fail the job, and prints the error annotation with the layer, the key and the reason before its JSON
    assert_eq!(r.exit_code, 0, "{r:?}");
    let annotation = format!("::error title=cache restore failed::layer=nx key={KEY} reason=Failed to restore: HTTP 503 from the cache service");
    assert_eq!(r.stdout.lines().next(), Some(annotation.as_str()), "{r:?}");
    let out = last_json(&r);
    assert_eq!((out["outcome"].clone(), out["problem"].clone(), out["recorded"].clone()), (json!("error"), json!("restore-error"), json!(true)), "{out}");

    // And the database holds one row with the lineage, the key, the outcome and the reason
    let rows = job.events(None, &["run_id", "attempt", "workflow", "job", "stage", "shard", "layer", "phase", "key_requested", "key_matched", "match_kind", "outcome", "reason", "duration_ms"]);
    assert_eq!(
        rows,
        vec![json!({ "run_id": "4242", "attempt": "1", "workflow": "CI core", "job": "core-tests", "stage": "core-tests", "shard": "1of3", "layer": "nx", "phase": "restore", "key_requested": KEY, "key_matched": null, "match_kind": "none", "outcome": "error", "reason": "Failed to restore: HTTP 503 from the cache service", "duration_ms": 2100 })]
    );

    // And the step summary has a red line, the log line is a warn event with the reason, and the source got the problem gauge
    assert!(read(&job.path("summary.md")).contains("🔴 restore failed: **nx** (core-tests) Failed to restore: HTTP 503"), "{}", read(&job.path("summary.md")));
    let line = r.stderr.lines().find(|l| l.contains("source=ci-cache") && l.contains("msg=\"cache.event\"")).unwrap_or_else(|| panic!("no cache.event line: {r:?}"));
    assert!(line.contains("level=warn") && line.contains("outcome=error") && line.contains("HTTP 503"), "{line}");
    let seen = job.gauges();
    assert_eq!(has(&seen, "ci.cache.problems", "nx", "restore-error"), Some(1.0), "{seen:?}");
    assert_eq!(has(&seen, "ci.cache.events", "nx", "restore-error"), Some(1.0), "{seen:?}");
}

#[test]
fn given_a_restore_cancelled_by_its_time_limit_when_it_is_recorded_then_it_is_a_timeout_with_the_reason_text() {
    // Given a restore step that ended cancelled, with no message of its own
    let job = Job::new();

    // When it is recorded as a timeout
    let r = job.event(&["sccache-flow-tests", "restore", "--outcome", "timeout", "--key", "sccache-flow-tests-Linux-X64-2026-W47-abc", "--started-ms", "1"]);

    // Then the annotation is an error naming the layer, the row says timeout with a reason that says why, and the stage is split from the layer
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(r.stdout.lines().next().unwrap().starts_with("::error title=cache restore failed::layer=sccache key=sccache-flow-tests-Linux-X64-2026-W47-abc reason=the cache step was cancelled"), "{r:?}");
    let rows = job.events(None, &["layer", "stage", "shard", "outcome", "reason", "timed"]);
    assert_eq!((rows[0]["layer"].clone(), rows[0]["stage"].clone(), rows[0]["outcome"].clone(), rows[0]["timed"].clone()), (json!("sccache"), json!("flow-tests"), json!("timeout"), json!(true)), "{rows:?}");
    assert!(rows[0]["reason"].as_str().unwrap().contains("time limit"), "{rows:?}");
    assert_eq!(has(&job.gauges(), "ci.cache.problems", "sccache", "restore-timeout"), Some(1.0));
}

#[test]
fn given_a_restore_that_matched_a_key_when_it_is_recorded_then_nx_s_directory_and_table_are_snapshotted_and_exported_to_the_job() {
    // Given a restore that matched a restore key and left two entries in Nx's cache directory and two rows in its table
    let job = Job::new();
    job.nx_home(&["h1", "h2"], &["h1", "h2"]);

    // When it is recorded
    let r = job.event(&["nx", "restore", "--outcome", "ok", "--hit", "false", "--key", KEY, "--matched-key", "nx-core-tests-1of3-Linux-X64-CI-core-4000-1", "--stage", "core-tests-1of3"]);

    // Then there is no annotation, and the row is a restore-key match with its entries and rows
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(!r.stdout.contains("::error") && !r.stdout.contains("::warning"), "{r:?}");
    let rows = job.events(None, &["match_kind", "key_matched", "outcome", "entries", "db_rows", "sized"]);
    assert_eq!(rows, vec![json!({ "match_kind": "restore-key", "key_matched": "nx-core-tests-1of3-Linux-X64-CI-core-4000-1", "outcome": "ok", "entries": 2, "db_rows": 2, "sized": true })]);

    // And the snapshot holds the hashes of both, and the job's environment names it, its stage and the matched key
    let snapshot: Value = serde_json::from_str(&read(&job.path("temp/nx-cache.restore.json"))).unwrap();
    assert_eq!((snapshot["entries"].clone(), snapshot["dbHashes"].clone(), snapshot["outcome"].clone()), (json!(["h1", "h2"]), json!(["h1", "h2"]), json!("ok")), "{snapshot}");
    let env = read(&job.path("github.env"));
    assert!(env.contains(&format!("WF_CACHE_RESTORE_FILE={}", job.path("temp/nx-cache.restore.json").display())), "{env}");
    assert!(env.contains("WF_CACHE_STAGE=core-tests-1of3") && env.contains("WF_CACHE_RESTORED_KEY=nx-core-tests-1of3-Linux-X64-CI-core-4000-1"), "{env}");
    assert_eq!(has(&job.gauges(), "ci.cache.events", "nx", "restore-ok"), Some(1.0));
}

#[test]
fn given_a_restore_that_matched_but_restored_no_entries_when_it_is_recorded_then_it_is_an_error() {
    // Given a restore that matched an entry and left Nx's cache directory empty
    let job = Job::new();
    job.nx_home(&[], &[]);

    // When it is recorded as ok
    let r = job.event(&["nx", "restore", "--outcome", "ok", "--key", KEY, "--matched-key", "nx-core-tests-1of3-Linux-X64-CI-core-4000-1", "--stage", "core-tests-1of3"]);

    // Then the verb turns it into an error that says what happened, shouted like any failed restore
    assert!(r.stdout.lines().next().unwrap().contains("::error title=cache restore failed::layer=nx key="), "{r:?}");
    assert!(r.stdout.lines().next().unwrap().contains("matched nx-core-tests-1of3-Linux-X64-CI-core-4000-1 and restored 0 entries"), "{r:?}");
    assert_eq!(last_json(&r)["problem"], "restore-empty");
    assert_eq!(job.events(None, &["outcome"]), vec![json!({ "outcome": "error" })]);
}

#[test]
fn given_a_save_skipped_while_tasks_ran_and_passed_when_it_is_recorded_then_it_is_an_error_that_their_results_are_lost() {
    // Given a job whose database holds two tasks that ran and passed and one that replayed
    let job = Job::new();
    job.record_tasks(&[("a:test", "h", "ran", true), ("b:test", "h", "ran", true), ("c:test", "h", "hit", true)]);

    // When the save decision "no new entries" is recorded
    let r = job.event(&["nx", "save", "--outcome", "skipped", "--key", KEY, "--stage", "core-tests-1of3", "--reason", "no new task results (809 restored, 809 now)", "--entries", "809"]);

    // Then it is an error annotation that names the layer, the reason and the number of tasks left behind
    let first = r.stdout.lines().next().unwrap();
    assert_eq!(first, format!("::error title=cache save skipped::layer=nx key={KEY} reason=no new task results (809 restored, 809 now); 2 task(s) ran and passed, and their results are not saved"), "{r:?}");
    assert_eq!(last_json(&r)["problem"], "save-skipped-tasks-ran");
    assert_eq!(has(&job.gauges(), "ci.cache.problems", "nx", "save-skipped-tasks-ran"), Some(1.0));
    assert!(read(&job.path("summary.md")).contains("🔴 save skipped: **nx** (core-tests)"));
}

#[test]
fn given_a_save_that_failed_when_it_is_recorded_then_the_annotation_says_save() {
    // Given a save step that failed
    let job = Job::new();

    // When it is recorded
    let r = job.event(&["pnpm", "save", "--outcome", "error", "--key", "pnpm-Linux-X64-abc", "--reason", "Unable to reserve cache with key pnpm-Linux-X64-abc"]);

    // Then the annotation is an error titled cache save failed
    assert_eq!(r.stdout.lines().next(), Some("::error title=cache save failed::layer=pnpm key=pnpm-Linux-X64-abc reason=Unable to reserve cache with key pnpm-Linux-X64-abc"), "{r:?}");
    assert_eq!(has(&job.gauges(), "ci.cache.problems", "pnpm", "save-error"), Some(1.0));
}

#[test]
fn given_a_clean_miss_when_it_is_recorded_then_it_is_a_row_and_nothing_is_shouted() {
    // Given a restore that found no key at all
    let job = Job::new();

    // When it is recorded
    let r = job.event(&["metro-app-web", "restore", "--outcome", "miss", "--key", "metro-app-web-Linux-X64-2026-W47-abc"]);

    // Then the row is a miss with no match, and no annotation or summary line was written
    assert!(!r.stdout.contains("::"), "{r:?}");
    assert_eq!(job.events(None, &["layer", "stage", "match_kind", "outcome", "reason"]), vec![json!({ "layer": "metro", "stage": "app-web", "match_kind": "none", "outcome": "miss", "reason": null })]);
    assert_eq!(read(&job.path("summary.md")), "");
}

#[test]
fn given_no_job_database_when_an_event_is_recorded_then_nothing_is_kept_and_the_failure_is_still_shouted() {
    // Given a run outside a CI job (the kit's default WF_CI_DB=off)
    // When a failed restore is recorded
    let r = run_wf(&["cache", "event", "nx", "restore", "--outcome", "error", "--reason", "boom"], &RunOpts::default());

    // Then the exit is 0, nothing was recorded, and the annotation is printed all the same
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert_eq!(last_json(&r)["recorded"], json!(false));
    assert!(r.stdout.starts_with("::error title=cache restore failed::layer=nx key=none reason=boom"), "{r:?}");
}

#[test]
fn given_an_outcome_the_table_does_not_know_when_it_is_recorded_then_the_command_line_is_refused() {
    // Given an outcome that is not one of ok, miss, timeout, error or skipped
    // When it is recorded
    let r = run_wf(&["cache", "event", "nx", "restore", "--outcome", "great"], &RunOpts::default());

    // Then the only non-zero exit of the verb says what is accepted
    assert_eq!(r.exit_code, 1, "{r:?}");
    assert!(last_json(&r)["error"].as_str().unwrap().contains("ok, miss, timeout, error, skipped"), "{r:?}");
}

const RESTORED_KEY: &str = "nx-core-tests-1of3-Linux-X64-CI-core-4000-1";

impl Job {
    /// The restore step as the action runs it: the snapshot of what the restore left is what the save gate compares with.
    fn restored(&self) {
        let r = self.event(&["nx", "restore", "--outcome", "ok", "--hit", "false", "--key", KEY, "--matched-key", RESTORED_KEY, "--stage", "core-tests-1of3"]);
        assert_eq!(r.exit_code, 0, "{r:?}");
    }

    fn gate(&self, extra: &[&str]) -> (RunResult, Value) {
        let mut argv = vec!["gate", "nx", "--key", KEY, "--stage", "core-tests-1of3"];
        argv.extend(extra);
        let mut full = vec!["cache"];
        full.extend(argv);
        let opts = self.job_env().env("GITHUB_OUTPUT", &self.path("github.output").display().to_string());
        let r = run_wf(&full, &opts);
        let out = last_json(&r);
        (r, out)
    }

    /// A Nx database in WAL mode, the way Nx opens it; the returned connection is the writer that is still open.
    fn wal_db(&self, rows: &[(&str, &str)]) -> Connection {
        let databases = self.home().join(".nx/ws/databases");
        std::fs::create_dir_all(&databases).unwrap();
        std::fs::create_dir_all(self.home().join(".nx/ws/cache")).unwrap();
        let conn = Connection::open(&databases.join("abc-v3.db")).unwrap();
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE IF NOT EXISTS cache_outputs (hash TEXT PRIMARY KEY, code INTEGER, size INTEGER, created_at TEXT)").unwrap();
        for (hash, created) in rows {
            conn.execute("INSERT OR REPLACE INTO cache_outputs VALUES (?1, 0, 1, ?2)", &[json!(hash), json!(created)]).unwrap();
        }
        conn
    }

    fn entry(&self, hash: &str) {
        let dir = self.home().join(".nx/ws/cache").join(hash);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("terminalOutput"), "x").unwrap();
    }

    fn ran(&self, task: &str, outcome: &str, passed: bool) {
        self.record_tasks(&[(task, "h1", outcome, passed)]);
    }
}

#[test]
fn given_a_task_that_re_ran_over_an_entry_the_restore_held_when_the_gate_decides_then_the_cache_is_saved_and_nothing_is_skipped() {
    // Given a restore that held entry h1 and its row, and a task that ran again over h1: the directory is rewritten in place, so the entry count is unchanged
    let job = Job::new();
    job.entry("h1");
    let _conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);
    job.restored();
    job.ran("crate-pipeline:cargo-contract", "ran", true);

    // When the save gate decides
    let (r, out) = job.gate(&[]);

    // Then it saves, because a task ran and passed, and says so in the step output and in its reason
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert_eq!(out["save"], json!(true), "{out}");
    assert!(out["reason"].as_str().unwrap().contains("1 task(s) ran and passed"), "{out}");
    assert_eq!(out["entries"]["added"], json!(0), "{out}");
    let output = read(&job.path("github.output"));
    assert!(output.contains("save=true") && output.contains("why=1 task(s) ran and passed"), "{output}");

    // And no skipped row exists for the loop to hide in
    assert_eq!(job.events(Some("save"), &["outcome"]), Vec::<Value>::new());
    assert!(!r.stdout.contains("::error"), "{r:?}");
}

#[test]
fn given_a_row_rewritten_in_place_and_no_ledger_when_the_gate_decides_then_the_moved_created_at_alone_saves() {
    // Given a restore of h1 and a job whose ledger is empty, in which Nx replaced the row of h1 with a newer created_at
    let job = Job::new();
    job.entry("h1");
    let conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);
    job.restored();
    conn.execute("INSERT OR REPLACE INTO cache_outputs VALUES ('h1', 0, 1, '2026-11-22 02:30:00')", &[]).unwrap();

    // When the save gate decides
    let (_, out) = job.gate(&[]);

    // Then it saves for the row alone: same entries, same row count, newer created_at
    assert_eq!((out["save"].clone(), out["tasksRan"].clone()), (json!(true), json!(0)), "{out}");
    assert_eq!((out["dbRows"]["before"].clone(), out["dbRows"]["now"].clone()), (json!(1), json!(1)), "{out}");
    assert!(out["reason"].as_str().unwrap().contains("created_at"), "{out}");
}

#[test]
fn given_a_new_entry_directory_and_nothing_else_when_the_gate_decides_then_the_listing_alone_saves() {
    // Given a restore of h1 and a job that stored the directory h2 without a ledger row or a database change
    let job = Job::new();
    job.entry("h1");
    let _conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);
    job.restored();
    job.entry("h2");

    // When the save gate decides
    let (_, out) = job.gate(&[]);

    // Then it saves and counts the added entry
    assert_eq!((out["save"].clone(), out["entries"]["added"].clone()), (json!(true), json!(1)), "{out}");
}

#[test]
fn given_every_task_replayed_and_nothing_changed_when_the_gate_decides_then_it_skips_and_records_why_as_a_row_without_an_error() {
    // Given a restore of h1 and a job whose only task replayed from it
    let job = Job::new();
    job.entry("h1");
    let _conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);
    job.restored();
    job.ran("crate-pipeline:cargo-contract", "hit", true);

    // When the save gate decides
    let (r, out) = job.gate(&[]);

    // Then it does not save, and the step output says so
    assert_eq!(out["save"], json!(false), "{out}");
    assert!(read(&job.path("github.output")).contains("save=false"));

    // And the skip is a row of CI_CACHE_EVENT with the reason and the entry counts, and not an error because no task ran
    let rows = job.events(Some("save"), &["phase", "outcome", "entries", "key_requested", "reason"]);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0]["phase"].clone(), rows[0]["outcome"].clone(), rows[0]["entries"].clone(), rows[0]["key_requested"].clone()), (json!("save"), json!("skipped"), json!(1), json!(KEY)), "{rows:?}");
    assert!(rows[0]["reason"].as_str().unwrap().starts_with("nothing new"), "{rows:?}");
    assert!(!r.stdout.contains("::error") && !r.stdout.contains("::warning"), "{r:?}");
    assert!(read(&job.path("summary.md")).contains("not saving, nothing new"), "{}", read(&job.path("summary.md")));
}

#[test]
fn given_rows_still_in_the_wal_when_the_gate_decides_then_they_are_flushed_into_the_database_file_the_archive_carries() {
    // Given a restore of h1 and a new row h2 that Nx wrote and that still lives only in the -wal file (checkpointing is off, the writer is open)
    let job = Job::new();
    job.entry("h1");
    let conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)", &[]).ok();
    job.restored();
    conn.execute("INSERT INTO cache_outputs VALUES ('h2', 0, 1, '2026-11-22 02:00:00')", &[]).unwrap();
    let db = job.home().join(".nx/ws/databases/abc-v3.db");
    let wal = job.home().join(".nx/ws/databases/abc-v3.db-wal");
    assert!(std::fs::metadata(&wal).map_or(0, |m| m.len()) > 0, "the row must start in the WAL");

    // When the save gate decides
    let (_, out) = job.gate(&[]);

    // Then it saves, the WAL is empty, and a copy of the database file alone (what the archive carries without a WAL) holds both rows
    assert_eq!((out["save"].clone(), out["dbRows"]["now"].clone()), (json!(true), json!(2)), "{out}");
    assert_eq!(std::fs::metadata(&wal).map_or(0, |m| m.len()), 0, "{out}");
    let alone = job.path("alone.db");
    std::fs::copy(&db, &alone).unwrap();
    let copy = Connection::open(&alone).unwrap();
    let hashes: Vec<String> = copy.query("SELECT hash FROM cache_outputs ORDER BY hash").unwrap().iter().map(|r| r["hash"].as_str().unwrap().to_string()).collect();
    assert_eq!(hashes, vec!["h1".to_string(), "h2".to_string()]);
}

#[test]
fn given_tasks_that_ran_but_a_cache_over_the_limit_when_the_gate_decides_then_the_skip_is_a_loud_error_and_a_row() {
    // Given a job whose task ran and passed, and a size limit its cache exceeds
    let job = Job::new();
    job.entry("h1");
    let _conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);
    job.restored();
    job.ran("crate-deploy:cargo-flow", "ran", true);

    // When the save gate decides with a limit of 0 MB
    let (r, out) = job.gate(&["--max-mb", "0"]);

    // Then nothing is saved, and the annotation is the save-skipped-tasks-ran error with the size reason
    assert_eq!(out["save"], json!(false), "{out}");
    assert!(r.stdout.contains("::warning::Nx cache is"), "{r:?}");
    let annotation = r.stdout.lines().find(|l| l.starts_with("::error title=cache save skipped::")).unwrap_or_else(|| panic!("no error annotation: {r:?}"));
    assert!(annotation.contains("over the size limit") && annotation.contains("1 task(s) ran and passed, and their results are not saved"), "{annotation}");
    assert_eq!(out["event"]["problem"], json!("save-skipped-tasks-ran"), "{out}");
    assert_eq!(job.events(Some("save"), &["outcome"]), vec![json!({ "outcome": "skipped" })]);
}

#[test]
fn given_no_restore_snapshot_when_the_gate_decides_then_a_cache_holding_entries_is_saved() {
    // Given a job whose restore left no snapshot (wf was missing then) and a cache with one entry and one row
    let job = Job::new();
    job.entry("h1");
    let _conn = job.wal_db(&[("h1", "2026-11-22 01:00:00")]);

    // When the save gate decides
    let (_, out) = job.gate(&[]);

    // Then it saves, comparing with an empty restore
    assert_eq!((out["save"].clone(), out["restoreSnapshot"].clone()), (json!(true), json!(false)), "{out}");
}
