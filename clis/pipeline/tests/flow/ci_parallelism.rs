//! The parallelism telemetry through the built binary: `wf ci resources` (runner samples and Nx task intervals), the run profile and the steps `wf ci timings`
//! keeps, and `wf ci concurrency`, against a loopback fake of the Actions API and job-local databases merged into a sealed file.
use crate::ci_timings::{job, line, served, step, wf};
use crate::support::otlp::gauges;
use crate::support::{run_wf, MockReply, MockServer, RunOpts};
use serde_json::{json, Value};
use std::path::Path;

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";

fn sample(t: i64, cpu: u32, mem: u32, psi_cpu: f64) -> String {
    let once = if t == 1005 { r#","cores":4,"runner":"GitHub Actions 7""# } else { "" };
    format!(r#"{{"t":{t},"cpu":{cpu},"memUsedMb":{mem},"memTotalMb":16000,"load1":1.5,"iowaitPct":2,"swapUsedMb":0,"procsRunning":3,"readBytes":1048576,"writeBytes":2097152,"psiCpu":{psi_cpu},"psiMem":0.5,"psiIo":1.0{once}}}"#)
}

fn write_stats(dir: &Path, job: &str, rows: &[String]) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(format!("stats-{job}.jsonl")), rows.join("\n")).unwrap();
}

/// The sealed file the job-local database at `local` merges into, then one query on it.
fn query(local: &Path, sql: &str) -> Value {
    let dir = local.parent().unwrap();
    let sealed = dir.join("ci.sealed").display().to_string();
    let opts = RunOpts::default().env("CI_DB_KEY", KEY);
    let merged = run_wf(&["ci", "db", "merge", "--sealed-file", &sealed, &local.display().to_string()], &opts);
    assert_eq!(merged.exit_code, 0, "{}{}", merged.stdout, merged.stderr);
    let q = run_wf(&["ci", "db", "query", "--sealed-file", &sealed, sql], &opts);
    line(&q)["rows"].clone()
}

fn seed_tasks(path: &Path, tasks: &[(&str, &str, i64, i64, f64)]) {
    let conn = wf_bucket::ci_db::open_ledger(path).unwrap();
    for (task, outcome, from, to, cpu) in tasks {
        conn.execute(
            "INSERT INTO CI_TASK (RUN_ID, SHA, TS, JOB, TASK, HASH, OUTCOME, MS, PASSED, STARTED_MS, ENDED_MS, CPU_S) VALUES ('9','abc',1,'core-tests',?1,?1,?2,?3,1,?4,?5,?6)",
            &[json!(task), json!(outcome), json!(to - from), json!(from), json!(to), json!(cpu)],
        )
        .unwrap();
    }
}

#[test]
fn given_a_jobs_runner_samples_when_its_resources_are_read_then_the_peaks_the_p95_and_the_seconds_idle_and_saturated_are_the_sampler_columns_of_one_ci_job_row() {
    // Given six samples 5 s apart: two idle, three over 90% and one under it with CPU pressure over 20
    let dir = tempfile::tempdir().unwrap();
    let stats = dir.path().join("runner-stats");
    let rows: Vec<String> = [(1005, 10, 1000, 0.0), (1010, 95, 4000, 5.0), (1015, 99, 6000, 8.0), (1020, 50, 3000, 30.0), (1025, 20, 2000, 0.0), (1030, 100, 5000, 12.0)].iter().map(|(t, c, m, p)| sample(*t, *c, *m, *p)).collect();
    write_stats(&stats, "core-tests", &rows);
    let local = dir.path().join("rows.sqlite");

    // When the resources are read and the report job merges its database
    let r = run_wf(&["ci", "resources", "--stats", &stats.display().to_string(), "--run", "9"], &RunOpts::default().env("WF_CI_DB", &local.display().to_string()).env("GITHUB_WORKFLOW", "CI core"));

    // Then the job's row has the runner, the cores, the peaks, the nearest-rank p95, the pressure peaks, the disk traffic and the seconds idle and saturated
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!((line(&r)["jobs"][0]["job"].clone(), line(&r)["tasks"].clone()), (json!("core-tests"), json!(0)));
    let sql = "SELECT JOB, WORKFLOW, RUNNER, CORES, SAMPLES, ROUND(CPU_AVG, 1) AS cpu_avg, CPU_P95, CPU_MAX, MEM_PEAK_MB, MEM_TOTAL_MB, PSI_CPU_MAX, PSI_IO_MAX, READ_MB, WRITE_MB, DURATION_S, IDLE_S, SATURATED_S FROM CI_JOB";
    assert_eq!(
        query(&local, sql),
        json!([{"job": "core-tests", "workflow": "CI core", "runner": "GitHub Actions 7", "cores": 4, "samples": 6, "cpu_avg": 62.3, "cpu_p95": 100.0, "cpu_max": 100.0, "mem_peak_mb": 6000.0, "mem_total_mb": 16000.0,
            "psi_cpu_max": 30.0, "psi_io_max": 1.0, "read_mb": 6.0, "write_mb": 12.0, "duration_s": 30.0, "idle_s": 10.0, "saturated_s": 20.0}])
    );
}

#[test]
fn given_nx_task_intervals_in_a_jobs_database_when_the_resources_are_read_then_each_task_that_ran_carries_its_cores_the_overlap_and_the_machine_it_saw() {
    // Given a job's samples, and its database with two overlapping tasks that ran and one that a cache replayed
    let dir = tempfile::tempdir().unwrap();
    let (stats, ledgers) = (dir.path().join("runner-stats"), dir.path().join("ci-db"));
    let rows: Vec<String> = [(1005, 20, 1000), (1010, 80, 2000), (1015, 100, 3000), (1020, 40, 2500), (1025, 10, 1500)].iter().map(|(t, c, m)| sample(*t, *c, *m, 0.0)).collect();
    write_stats(&stats, "core-tests", &rows);
    seed_tasks(&ledgers.join("ci-db-core-tests/rows.sqlite"), &[("app:test", "ran", 1_005_000, 1_015_000, 20.0), ("lib:test", "ran", 1_012_000, 1_022_000, 5.0), ("app:lint", "hit", 1_006_000, 1_006_100, 0.0)]);
    let local = dir.path().join("rows.sqlite");

    // When the resources are read
    let r = run_wf(&["ci", "resources", "--stats", &stats.display().to_string(), "--ledgers", &ledgers.display().to_string(), "--run", "9"], &RunOpts::default().env("WF_CI_DB", &local.display().to_string()));

    // Then only the tasks that ran carry the resource columns of their CI_TASK row (in the job's own database, which the merge brings along); each has its seconds, its share of the stage's CPU, the cores that makes, the two that overlapped, and the average CPU and memory peak of the samples over its interval
    assert_eq!((r.exit_code, line(&r)["tasks"].clone()), (0, json!(2)), "{}{}", r.stdout, r.stderr);
    let ledger = ledgers.join("ci-db-core-tests/rows.sqlite");
    assert_eq!(
        query(&ledger, "SELECT JOB, TASK, STARTED_MS / 1000 AS STARTED, ENDED_MS / 1000 AS ENDED, MS / 1000.0 AS SECONDS, CPU_S, CORES_USED, CONCURRENT, CPU_AVG, MEM_PEAK_MB FROM CI_TASK WHERE CORES_USED IS NOT NULL ORDER BY TASK"),
        json!([
            {"job": "core-tests", "task": "app:test", "STARTED": 1005, "ENDED": 1015, "SECONDS": 10.0, "cpu_s": 20.0, "cores_used": 2.0, "concurrent": 2, "cpu_avg": 90.0, "mem_peak_mb": 3000.0},
            {"job": "core-tests", "task": "lib:test", "STARTED": 1012, "ENDED": 1022, "SECONDS": 10.0, "cpu_s": 5.0, "cores_used": 0.5, "concurrent": 2, "cpu_avg": 50.0, "mem_peak_mb": 3000.0}
        ])
    );
    assert_eq!(query(&ledger, "SELECT TASK, CORES_USED FROM CI_TASK WHERE OUTCOME = 'hit'"), json!([{"task": "app:lint", "cores_used": null}]));
}

fn timed(name: &str, created: &str, started: &str, completed: &str) -> Value {
    job(name, created, started, completed, vec![])
}

#[test]
fn given_a_run_of_jobs_in_a_chain_and_two_shards_when_its_timings_are_read_then_the_profile_has_the_peak_the_efficiency_the_waits_and_the_critical_path() {
    // Given plan, wf-build, two shards of different length that run together, a report, and a skipped job
    let run = json!({"id": 90, "name": "CI core", "status": "in_progress", "created_at": "2026-11-19T10:00:00Z", "run_started_at": "2026-11-19T10:00:00Z", "head_sha": "abc", "workflow_id": 5, "head_branch": "dev"});
    let mut skipped = timed("run / deploy", "10:13:01", "10:13:01", "10:13:01");
    skipped["conclusion"] = json!("skipped");
    let jobs = json!({"total_count": 6, "jobs": [
        timed("run / plan", "10:00:00", "10:00:05", "10:01:00"),
        timed("run / wf-build", "10:01:00", "10:01:01", "10:03:00"),
        timed("run / core-tests (1/2)", "10:03:00", "10:03:01", "10:13:01"),
        timed("run / core-tests (2/2)", "10:03:00", "10:03:02", "10:08:02"),
        timed("run / report", "10:13:01", "10:13:02", "10:13:30"),
        skipped,
    ]});
    let server = served(&[("/repos/o/r/actions/runs/90", run), ("/repos/o/r/actions/runs/90/jobs?per_page=100&page=1", jobs)]);
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("rows.sqlite");

    // When the timings are read in a job with a local database
    let r = wf(&server, &["timings", "--run", "90"], &[("WF_CI_DB", &local.display().to_string())]);

    // Then 1102 runner seconds ran over 810 s of wall with at most two jobs at once: an efficiency of 1102 / (810 x 2), the waits sum to 10 s with 5 s the longest, and the critical path runs through the longer shard
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let p = &line(&r)["profile"];
    assert_eq!((p["jobs"].clone(), p["peak_jobs"].clone(), p["runner_s"].clone(), p["wall_s"].clone(), p["queue_s_total"].clone(), p["queue_s_max"].clone()), (json!(5), json!(2), json!(1102.0), json!(810.0), json!(10.0), json!(5.0)));
    assert!((p["parallel_efficiency"].as_f64().unwrap() - 1102.0 / 1620.0).abs() < 1e-9 && (p["avg_jobs"].as_f64().unwrap() - 1102.0 / 810.0).abs() < 1e-9, "{p}");
    assert_eq!((p["critical_path_job"].clone(), p["critical_path_s"].clone()), (json!("plan > wf-build > core-tests (1/2) > report"), json!(805.0)));
    // and the sealed database has the same row, keyed by the run
    let rows = query(&local, "SELECT RUN_ID, WORKFLOW, PEAK_JOBS, CRITICAL_PATH_S FROM CI_RUN");
    assert_eq!(rows, json!([{"run_id": "90", "workflow": "CI core", "peak_jobs": 2, "critical_path_s": 805.0}]));
}

#[test]
fn given_a_job_on_a_named_runner_with_setup_steps_when_its_timings_are_kept_then_ci_step_has_every_step_and_ci_job_the_wait_to_start_and_the_runner() {
    // Given a job that waited 30 s, ran on a named runner, and has a setup step and a test step; and a job cancelled while pending
    let run = json!({"id": 91, "name": "CI core", "status": "completed", "created_at": "2026-11-19T10:00:00Z", "run_started_at": "2026-11-19T10:00:00Z", "head_sha": "abc"});
    let mut on_runner = job("run / core-tests (1/2)", "10:00:00", "10:00:30", "10:10:30", vec![step("Set up job", "10:00:31", "10:00:35"), step("Checkout", "10:00:35", "10:00:55"), step("Core tests", "10:00:55", "10:10:30")]);
    on_runner["runner_name"] = json!("GitHub Actions 7");
    let mut pending = job("run / core-tests (2/2)", "10:00:00", "10:00:00", "10:04:00", vec![]);
    pending["conclusion"] = json!("cancelled");
    pending["started_at"] = Value::Null;
    let server = served(&[("/repos/o/r/actions/runs/91", run), ("/repos/o/r/actions/runs/91/jobs?per_page=100&page=1", json!({"total_count": 2, "jobs": [on_runner, pending]}))]);
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("rows.sqlite");

    // When the timings are kept
    let r = wf(&server, &["timings", "--run", "91"], &[("WF_CI_DB", &local.display().to_string())]);

    // Then every step is a row with its length, and the job row has the wait from creation to start and the runner; the job that never started has neither
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!(
        query(&local, "SELECT STEP_NO, STEP, DURATION_S, CONCLUSION FROM CI_STEP WHERE JOB = 'core-tests (1/2)' ORDER BY STEP_NO"),
        json!([{"step_no": 1, "step": "Set up job", "duration_s": 4.0, "conclusion": "success"}, {"step_no": 2, "step": "Checkout", "duration_s": 20.0, "conclusion": "success"}, {"step_no": 3, "step": "Core tests", "duration_s": 575.0, "conclusion": "success"}])
    );
    assert_eq!(
        query(&local, "SELECT JOB, QUEUED_S, RUNNER FROM CI_JOB ORDER BY JOB"),
        json!([{"job": "core-tests (1/2)", "queued_s": 30, "runner": "GitHub Actions 7"}, {"job": "core-tests (2/2)", "queued_s": null, "runner": null}])
    );
}

fn running(name: &str, status: &str) -> Value {
    json!({"id": 1, "name": name, "status": status, "conclusion": null, "created_at": "2026-11-19T10:00:00Z", "started_at": null, "completed_at": null, "steps": []})
}

#[test]
fn given_runs_in_progress_and_queued_across_workflows_when_concurrency_is_read_then_busy_queued_runs_and_headroom_are_counted_per_workflow_and_in_all() {
    // Given two workflows with runs in progress and one queued run (the first run listed under both statuses), with 5 jobs running and 3 waiting
    let runs = |ids: &[(u64, &str)]| json!({"total_count": ids.len(), "workflow_runs": ids.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>()});
    let jobs = |list: Vec<Value>| json!({"total_count": list.len(), "jobs": list});
    let server = served(&[
        ("/repos/o/r/actions/runs?status=in_progress&per_page=100", runs(&[(1, "CI core"), (2, "CI mobile e2e")])),
        ("/repos/o/r/actions/runs?status=queued&per_page=100", runs(&[(3, "CI core"), (1, "CI core")])),
        ("/repos/o/r/actions/runs/1/jobs?per_page=100&page=1", jobs(vec![running("run / a", "in_progress"), running("run / b", "in_progress"), running("run / c", "in_progress"), running("run / d", "queued")])),
        ("/repos/o/r/actions/runs/2/jobs?per_page=100&page=1", jobs(vec![running("run / e", "in_progress"), running("run / f", "in_progress")])),
        ("/repos/o/r/actions/runs/3/jobs?per_page=100&page=1", jobs(vec![running("run / g", "queued"), running("run / h", "queued")])),
    ]);
    let source = MockServer::start(None);
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("rows.sqlite");

    // When the concurrency is read at the end of run 7
    let r = wf(&server, &["concurrency", "--phase", "end", "--run", "7"], &[("WF_CI_DB", &local.display().to_string()), ("WF_CI_METRICS", ""), ("WF_CI_METRICS_BASE", &format!("http://127.0.0.1:{}", source.port)), ("WF_CI_NOW", "2026-11-19T10:00:00Z")]);

    // Then the line is the account's: 5 busy of the cap of 20, 3 queued, 3 runs, headroom 15, and each workflow has its own counts
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let out = line(&r);
    assert_eq!((out["busy"].clone(), out["queued"].clone(), out["runs_active"].clone(), out["headroom"].clone(), out["cap"].clone()), (json!(5), json!(3), json!(3), json!(15), json!(20)));
    assert_eq!(out["workflows"], json!([{"workflow": "CI core", "busy": 3, "queued": 3, "runs_active": 2}, {"workflow": "CI mobile e2e", "busy": 2, "queued": 0, "runs_active": 1}]));
    // and the rows are in CI_CONCURRENCY with the phase and the account's headroom on each
    assert_eq!(
        query(&local, "SELECT RUN_ID, PHASE, WORKFLOW, BUSY, QUEUED, RUNS_ACTIVE, CAP, HEADROOM FROM CI_CONCURRENCY ORDER BY WORKFLOW"),
        json!([
            {"run_id": "7", "phase": "end", "workflow": "CI core", "busy": 3, "queued": 3, "runs_active": 2, "cap": 20, "headroom": 15},
            {"run_id": "7", "phase": "end", "workflow": "CI mobile e2e", "busy": 2, "queued": 0, "runs_active": 1, "cap": 20, "headroom": 15},
            {"run_id": "7", "phase": "end", "workflow": "all", "busy": 5, "queued": 3, "runs_active": 3, "cap": 20, "headroom": 15}
        ])
    );
    // and the gauges went out with the workflow as scope and the phase as name
    let seen = gauges(&source.requests());
    let value = |metric: &str, scope: &str| seen.iter().find(|g| g.metric == metric && g.scope == scope && g.name == "end").map(|g| g.value);
    assert_eq!((value("ci.runners.busy", "all"), value("ci.runners.queued", "all"), value("ci.runners.headroom", "CI core")), (Some(5.0), Some(3.0), Some(15.0)), "{seen:?}");
}

#[test]
fn given_an_unreadable_actions_api_when_concurrency_is_read_then_it_says_why_and_still_exits_zero() {
    // Given an API that refuses the listing
    let server = MockServer::start(None);
    server.routes(&[("GET /repos/o/r/actions/runs?status=in_progress&per_page=100", MockReply::json(403, json!({"message": "forbidden"})))]);

    // When the concurrency is read
    let r = wf(&server, &["concurrency", "--run", "7"], &[]);

    // Then the line says it failed with a next step, and the job is not failed
    assert_eq!((r.exit_code, line(&r)["ok"].clone()), (0, json!(false)), "{}{}", r.stdout, r.stderr);
    assert!(line(&r)["next"].as_str().is_some_and(|n| n.contains("actions:read")), "{}", r.stdout);
}

fn plain_sample(t: i64, cpu: u32, iowait: u32) -> String {
    format!(r#"{{"t":{t},"cpu":{cpu},"iowaitPct":{iowait}}}"#)
}

/// The steps of run 92 as `wf ci timings` keeps them in a job-local database: a 10 s setup, a 40 s install and a 30 s test step of core-tests shard 1.
fn kept_steps(dir: &Path) -> std::path::PathBuf {
    let run = json!({"id": 92, "name": "CI core", "status": "completed", "created_at": "2026-11-19T10:00:00Z", "run_started_at": "2026-11-19T10:00:00Z", "head_sha": "abc"});
    let steps = vec![step("Set up job", "10:00:00", "10:00:10"), step("Run ./.github/actions/install-test-deps", "10:00:10", "10:00:50"), step("Flow tests", "10:00:50", "10:01:20")];
    let jobs = json!({"total_count": 1, "jobs": [job("run / core-tests (1/3)", "10:00:00", "10:00:00", "10:01:20", steps)]});
    let server = served(&[("/repos/o/r/actions/runs/92", run), ("/repos/o/r/actions/runs/92/jobs?per_page=100&page=1", jobs)]);
    let local = dir.join("rows.sqlite");
    let r = wf(&server, &["timings", "--run", "92"], &[("WF_CI_DB", &local.display().to_string())]);
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    local
}

#[test]
fn given_a_jobs_samples_and_its_kept_steps_when_the_resources_are_read_then_each_step_has_its_idle_and_saturated_seconds_and_the_merge_keeps_each_row_once() {
    // Given the steps of a job kept in its database and its samples every 5 s: idle through setup and install (I/O wait 10% during the install), busy through the test step
    let dir = tempfile::tempdir().unwrap();
    let stats = dir.path().join("runner-stats");
    let t0 = 1_795_082_400;
    let rows: Vec<String> = (1..=16).map(|i| plain_sample(t0 + i * 5, if i <= 10 { 5 } else { 95 }, if (3..=10).contains(&i) { 10 } else { 0 })).collect();
    write_stats(&stats, "core-tests-1", &rows);
    let local = kept_steps(dir.path());
    let stats_arg = stats.display().to_string();
    let source = MockServer::start(None);
    let read = || {
        run_wf(
            &["ci", "resources", "--stats", &stats_arg, "--run", "92", "--send"],
            &RunOpts::default().env("WF_CI_DB", &local.display().to_string()).env("WF_CI_METRICS", "on").env("WF_CI_METRICS_BASE", &format!("http://127.0.0.1:{}", source.port)),
        )
    };

    // When the resources are read, twice (a retried report job), and the database is merged
    let (first, second) = (read(), read());

    // Then CI_STEP has one row per step with its duration, the idle and saturated seconds of the samples over it and their I/O wait average, each once
    assert_eq!((first.exit_code, line(&first)["steps"].clone(), second.exit_code), (0, json!(3), 0), "{}{}", first.stdout, first.stderr);
    assert_eq!(
        query(&local, "SELECT RUN_ID, JOB, STEP_NO, STEP, DURATION_S, IDLE_S, SATURATED_S, IOWAIT_AVG FROM CI_STEP WHERE IDLE_S IS NOT NULL ORDER BY STEP_NO"),
        json!([
            {"run_id": "92", "job": "core-tests (1/3)", "step_no": 1, "step": "Set up job", "duration_s": 10.0, "idle_s": 10.0, "saturated_s": 0.0, "iowait_avg": 0.0},
            {"run_id": "92", "job": "core-tests (1/3)", "step_no": 2, "step": "Run ./.github/actions/install-test-deps", "duration_s": 40.0, "idle_s": 40.0, "saturated_s": 0.0, "iowait_avg": 10.0},
            {"run_id": "92", "job": "core-tests (1/3)", "step_no": 3, "step": "Flow tests", "duration_s": 30.0, "idle_s": 0.0, "saturated_s": 30.0, "iowait_avg": 0.0}
        ])
    );
    // And only the step over 30 s is a gauge of idle seconds, named by its job and step
    let seen = gauges(&source.requests());
    let idle: Vec<(String, String, f64)> = seen.iter().filter(|g| g.metric == "ci.step.idle_s").map(|g| (g.scope.clone(), g.name.clone(), g.value)).collect();
    assert!(!idle.is_empty() && idle.iter().all(|g| *g == ("core-tests (1/3)".to_string(), "Run ./.github/actions/install-test-deps".to_string(), 40.0)), "{idle:?}");
}

#[test]
fn given_a_job_with_no_kept_steps_or_no_samples_when_the_resources_are_read_then_no_step_row_is_made_and_the_job_row_still_is() {
    // Given samples of a job whose database has no CI_STEP (the first run after the table existed)
    let dir = tempfile::tempdir().unwrap();
    let stats = dir.path().join("runner-stats");
    write_stats(&stats, "core-tests-1", &[plain_sample(1_795_082_405, 5, 0), plain_sample(1_795_082_410, 5, 0)]);
    let local = dir.path().join("rows.sqlite");

    // When the resources are read
    let r = run_wf(&["ci", "resources", "--stats", &stats.display().to_string(), "--run", "93"], &RunOpts::default().env("WF_CI_DB", &local.display().to_string()));

    // Then the job has its row and no step row exists
    assert_eq!((r.exit_code, line(&r)["steps"].clone(), line(&r)["jobs"][0]["job"].clone()), (0, json!(0), json!("core-tests-1")), "{}{}", r.stdout, r.stderr);
    assert_eq!(query(&local, "SELECT COUNT(*) AS n FROM CI_STEP WHERE IDLE_S IS NOT NULL"), json!([{"n": 0}]));
}

#[test]
fn given_an_api_call_log_when_a_ci_command_reads_a_stand_in_server_then_the_log_stays_empty() {
    // Given a stand-in API that refuses the run listing (as a job's flow tests run it), and the job's log for GitHub calls
    let server = MockServer::start(None);
    server.routes(&[("GET /repos/o/r/actions/runs?status=in_progress&per_page=100", MockReply::json(403, json!({"message": "forbidden"})))]);
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("api-calls.tsv");

    // When the concurrency is read from it
    let r = wf(&server, &["concurrency", "--run", "7"], &[("WF_GITHUB_API_LOG", &log.display().to_string())]);

    // Then no line is written: only calls to the real API spend the installation's budget
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert!(!log.exists(), "{}", std::fs::read_to_string(&log).unwrap_or_default());
}
