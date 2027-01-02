//! `wf cache event`: every restore and save of a CI cache layer is a row of CI_CACHE_EVENT, and a failed one is shouted (an error annotation, a red summary line,
//! a gauge) without ever failing the job. The verb is entered through the thin `build-cache` binary's argv; the job's database is a temp file, the step summary and
//! `GITHUB_ENV` are temp files the runner would own, the metrics source a loopback double.
use crate::support::otlp::{gauges, Gauge};
use crate::support::{last_json, run_wf, MockServer, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const KEY: &str = "pnpm-core-tests-1of3-Linux-X64-CI-core-4242-1";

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

    fn job_env(&self) -> RunOpts {
        RunOpts::default()
            .env("WF_CI_DB", &self.path("rows.sqlite").display().to_string())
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
        run_wf(&argv, &self.job_env())
    }

    /// The job database's cache events (of one phase when given), each as the named fields.
    fn events(&self, phase: Option<&str>, fields: &[&str]) -> Vec<Value> {
        let events = ci_database::ci_db::cache_events_of(&self.path("rows.sqlite"), None).unwrap();
        events
            .iter()
            .filter(|e| phase.is_none_or(|p| e.phase == p))
            .map(|e| {
                let all = json!({
                    "run_id": e.run, "attempt": e.attempt, "workflow": e.workflow, "job": e.job, "stage": e.stage, "shard": e.shard, "layer": e.layer, "phase": e.phase,
                    "key_requested": e.key_requested, "key_matched": e.key_matched, "match_kind": e.match_kind, "outcome": e.outcome, "reason": e.reason, "duration_ms": e.duration_ms,
                    "timed": e.duration_ms.is_some_and(|ms| ms > 0), "sized": e.size_bytes.is_some_and(|b| b > 0),
                });
                Value::Object(fields.iter().map(|f| (f.to_string(), all[f].clone())).collect())
            })
            .collect()
    }

    fn gauges(&self) -> Vec<Gauge> {
        gauges(&self.source.requests())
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
    // Given a CI job whose cache restore step failed with the cache service's own message
    let job = Job::new();

    // When the failure is recorded
    let r = job.event(&["packages", "restore", "--outcome", "error", "--key", KEY, "--stage", "core-tests-1of3", "--reason", "Failed to restore: HTTP 503 from the cache service", "--duration-ms", "2100"]);

    // Then the verb does not fail the job, and prints the error annotation with the layer, the key and the reason before its JSON
    assert_eq!(r.exit_code, 0, "{r:?}");
    let annotation = format!("::error title=cache restore failed::layer=packages key={KEY} reason=Failed to restore: HTTP 503 from the cache service");
    assert_eq!(r.stdout.lines().next(), Some(annotation.as_str()), "{r:?}");
    let out = last_json(&r);
    assert_eq!((out["outcome"].clone(), out["problem"].clone(), out["recorded"].clone()), (json!("error"), json!("restore-error"), json!(true)), "{out}");

    // And the database holds one row with the lineage, the key, the outcome and the reason
    let rows = job.events(None, &["run_id", "attempt", "workflow", "job", "stage", "shard", "layer", "phase", "key_requested", "key_matched", "match_kind", "outcome", "reason", "duration_ms"]);
    assert_eq!(
        rows,
        vec![json!({ "run_id": "4242", "attempt": "1", "workflow": "CI core", "job": "core-tests", "stage": "core-tests", "shard": "1of3", "layer": "packages", "phase": "restore", "key_requested": KEY, "key_matched": null, "match_kind": "none", "outcome": "error", "reason": "Failed to restore: HTTP 503 from the cache service", "duration_ms": 2100 })]
    );

    // And the step summary has a red line, the log line is a warn event with the reason, and the source got the problem gauge
    assert!(read(&job.path("summary.md")).contains("🔴 restore failed: **packages** (core-tests) Failed to restore: HTTP 503"), "{}", read(&job.path("summary.md")));
    let line = r.stderr.lines().find(|l| l.contains("source=ci-cache") && l.contains("msg=\"cache.event\"")).unwrap_or_else(|| panic!("no cache.event line: {r:?}"));
    assert!(line.contains("level=warn") && line.contains("outcome=error") && line.contains("HTTP 503"), "{line}");
    let seen = job.gauges();
    assert_eq!(has(&seen, "ci.cache.problems", "packages", "restore-error"), Some(1.0), "{seen:?}");
    assert_eq!(has(&seen, "ci.cache.events", "packages", "restore-error"), Some(1.0), "{seen:?}");
}

#[test]
fn given_a_restore_cancelled_by_its_time_limit_when_it_is_recorded_then_it_is_a_timeout_with_the_reason_text() {
    // Given a restore step that ended cancelled, with no message of its own
    let job = Job::new();

    // When it is recorded as a timeout
    let r = job.event(&["compiler-flow-tests", "restore", "--outcome", "timeout", "--key", "sccache-flow-tests-Linux-X64-2026-W47-abc", "--started-ms", "1"]);

    // Then the annotation is an error naming the layer, the row says timeout with a reason that says why, and the stage is split from the layer
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(r.stdout.lines().next().unwrap().starts_with("::error title=cache restore failed::layer=compiler key=sccache-flow-tests-Linux-X64-2026-W47-abc reason=the cache step was cancelled"), "{r:?}");
    let rows = job.events(None, &["layer", "stage", "shard", "outcome", "reason", "timed"]);
    assert_eq!((rows[0]["layer"].clone(), rows[0]["stage"].clone(), rows[0]["outcome"].clone(), rows[0]["timed"].clone()), (json!("compiler"), json!("flow-tests"), json!("timeout"), json!(true)), "{rows:?}");
    assert!(rows[0]["reason"].as_str().unwrap().contains("time limit"), "{rows:?}");
    assert_eq!(has(&job.gauges(), "ci.cache.problems", "compiler", "restore-timeout"), Some(1.0));
}

#[test]
fn given_a_restore_that_matched_an_older_key_when_it_is_recorded_then_it_is_a_quiet_row_with_the_size_it_left() {
    // Given a restore that matched a restore key and left a file
    let job = Job::new();
    std::fs::create_dir_all(job.path("store/pkg")).unwrap();
    std::fs::write(job.path("store/pkg/file"), "x").unwrap();

    // When it is recorded with the directory it filled
    let r = job.event(&["packages", "restore", "--outcome", "ok", "--hit", "false", "--key", KEY, "--matched-key", "pnpm-Linux-X64-old", "--path", &job.path("store").display().to_string()]);

    // Then nothing is shouted, and the row is a restore-key match with a size
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(!r.stdout.contains("::"), "{r:?}");
    assert_eq!(job.events(None, &["match_kind", "key_matched", "outcome", "sized"]), vec![json!({ "match_kind": "restore-key", "key_matched": "pnpm-Linux-X64-old", "outcome": "ok", "sized": true })]);
    assert_eq!(has(&job.gauges(), "ci.cache.events", "packages", "restore-ok"), Some(1.0));
}

#[test]
fn given_a_save_that_failed_when_it_is_recorded_then_the_annotation_says_save() {
    // Given a save step that failed
    let job = Job::new();

    // When it is recorded
    let r = job.event(&["packages", "save", "--outcome", "error", "--key", "pnpm-Linux-X64-abc", "--reason", "Unable to reserve cache with key pnpm-Linux-X64-abc"]);

    // Then the annotation is an error titled cache save failed
    assert_eq!(r.stdout.lines().next(), Some("::error title=cache save failed::layer=packages key=pnpm-Linux-X64-abc reason=Unable to reserve cache with key pnpm-Linux-X64-abc"), "{r:?}");
    assert_eq!(has(&job.gauges(), "ci.cache.problems", "packages", "save-error"), Some(1.0));
}

#[test]
fn given_a_clean_miss_when_it_is_recorded_then_it_is_a_row_and_nothing_is_shouted() {
    // Given a restore that found no key at all
    let job = Job::new();

    // When it is recorded
    let r = job.event(&["bundler-app-web", "restore", "--outcome", "miss", "--key", "metro-app-web-Linux-X64-2026-W47-abc"]);

    // Then the row is a miss with no match, and no annotation or summary line was written
    assert!(!r.stdout.contains("::"), "{r:?}");
    assert_eq!(job.events(None, &["layer", "stage", "match_kind", "outcome", "reason"]), vec![json!({ "layer": "bundler", "stage": "app-web", "match_kind": "none", "outcome": "miss", "reason": null })]);
    assert_eq!(read(&job.path("summary.md")), "");
}

#[test]
fn given_no_job_database_when_an_event_is_recorded_then_nothing_is_kept_and_the_failure_is_still_shouted() {
    // Given a run outside a CI job (the kit's default WF_CI_DB=off)
    // When a failed restore is recorded
    let r = run_wf(&["cache", "event", "packages", "restore", "--outcome", "error", "--reason", "boom"], &RunOpts::default());

    // Then the exit is 0, nothing was recorded, and the annotation is printed all the same
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert_eq!(last_json(&r)["recorded"], json!(false));
    assert!(r.stdout.starts_with("::error title=cache restore failed::layer=packages key=none reason=boom"), "{r:?}");
}

#[test]
fn given_an_outcome_the_table_does_not_know_when_it_is_recorded_then_the_command_line_is_refused() {
    // Given an outcome that is not one of ok, miss, timeout, error or skipped
    // When it is recorded
    let r = run_wf(&["cache", "event", "packages", "restore", "--outcome", "great"], &RunOpts::default());

    // Then the only non-zero exit of the verb says what is accepted
    assert_eq!(r.exit_code, 1, "{r:?}");
    assert!(last_json(&r)["error"].as_str().unwrap().contains("ok, miss, timeout, error, skipped"), "{r:?}");
}

