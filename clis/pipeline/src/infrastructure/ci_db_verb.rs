//! `wf ci db merge|record|query`: the CI database of `wf_bucket::ci_db`, which keeps what CI used to send to HEALTH_RPT. `merge` folds the
//! jobs' local files into the sealed database on the state ref (the report job), `record` adds one JSON row to the job's local file, and
//! `query` runs one SQL statement on an unsealed working copy. `--sealed-file <path>` uses a sealed file instead of the state ref.
use serde_json::{json, Map, Value};
use wf_bucket::ci_db::{self, Working};

fn fail(error: impl Into<String>, next: &str) -> i32 {
    println!("{}", json!({ "ok": false, "error": error.into(), "next": next }));
    1
}

fn take(args: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == flag) {
        None => Ok(None),
        Some(i) if i + 1 < args.len() => {
            let value = args.remove(i + 1);
            args.remove(i);
            Ok(Some(value))
        }
        Some(_) => Err(format!("{flag} takes a value")),
    }
}

fn working(sealed_file: &Option<String>) -> Result<Working, String> {
    match sealed_file {
        None => Working::fetch(),
        Some(path) => Working::from_sealed(ci_db::key()?, std::fs::read(path).ok()),
    }
}

fn save(work: &Working, sealed_file: &Option<String>, message: &str) -> Result<Value, String> {
    match sealed_file {
        None => work.publish(message).map(|commit| json!(commit)),
        Some(path) => std::fs::write(path, work.sealed()?).map(|()| Value::Null).map_err(|e| format!("{path}: {e}")),
    }
}

const DASHBOARD_RUNS: &str = "
    WITH recent AS (
        SELECT RUN_ID, WALL_S, RUNNER_S, QUEUE_S_TOTAL, PEAK_JOBS, AVG_JOBS, JOBS,
               CRITICAL_PATH_JOB, CRITICAL_PATH_S, PARALLEL_EFFICIENCY,
               CASE WORKFLOW
                 WHEN 'mobile_build+publish+release-testing' THEN 'mobile-build'
                 WHEN 'mobile_core+lint+pre-release-testing' THEN 'mobile-core'
                 WHEN 'backend_core+lint+pre-release-testing' THEN 'backend-core'
                 WHEN 'backend_build+deploy+release-testing' THEN 'backend-build'
                 WHEN 'cli_core+lint+pre-release-testing' THEN 'cli-core'
                 WHEN 'cli_build+publish+release-testing' THEN 'cli-build'
               END AS workflow
        FROM CI_RUN_PROFILE
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 300
    ), cache AS (
        SELECT e.RUN_ID,
               SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
               SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME IN ('ok', 'miss', 'timeout', 'error') THEN 1 ELSE 0 END) AS attempts,
               SUM(CASE WHEN e.PHASE = 'save' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS puts,
               SUM(CASE WHEN e.OUTCOME IN ('error', 'timeout') THEN 1 ELSE 0 END) AS errors,
               AVG(CASE WHEN e.PHASE = 'restore' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS getAvgMs,
               AVG(CASE WHEN e.PHASE = 'save' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS putAvgMs
        FROM recent JOIN CI_CACHE_EVENTS e USING (RUN_ID)
        GROUP BY e.RUN_ID
    ), nx AS (
        SELECT n.RUN_ID,
               SUM(CASE WHEN n.OUTCOME = 'hit' THEN 1 ELSE 0 END) AS nxHits,
               SUM(CASE WHEN n.OUTCOME = 'ran' THEN 1 ELSE 0 END) AS nxMisses,
               COUNT(*) AS nxTotal
        FROM recent JOIN NX_TASKS n USING (RUN_ID)
        GROUP BY n.RUN_ID
    ), jobs AS (
        SELECT j.RUN_ID,
               SUM(CASE WHEN j.CONCLUSION = 'success' THEN 1 ELSE 0 END) AS jobsPassed,
               SUM(CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN 1 ELSE 0 END) AS jobsFailed
        FROM recent JOIN CI_JOBS j USING (RUN_ID)
        GROUP BY j.RUN_ID
    ), dates AS (
        SELECT j.RUN_ID, MIN(j.STARTED) AS started
        FROM recent JOIN CI_JOBS j USING (RUN_ID)
        WHERE j.STARTED > 0 GROUP BY j.RUN_ID
    )
    SELECT RUN_ID AS runId, workflow, strftime('%Y-%m-%dT%H:%M:%fZ', started, 'unixepoch') AS recordedAt,
           WALL_S AS wallSeconds, RUNNER_S AS runnerSeconds,
           QUEUE_S_TOTAL AS queueSeconds, PEAK_JOBS AS peakJobs,
           AVG_JOBS AS avgJobs, JOBS AS jobsCount,
           CRITICAL_PATH_JOB AS criticalPathJob, CRITICAL_PATH_S AS criticalPathSeconds,
           PARALLEL_EFFICIENCY AS parallelEfficiency,
           cache.hits AS cacheHits, cache.attempts AS cacheAttempts,
           cache.puts AS cachePuts, cache.errors AS cacheErrors,
           cache.getAvgMs AS cacheGetAvgMs, cache.putAvgMs AS cachePutAvgMs,
           nx.nxHits AS nxHits, nx.nxMisses AS nxMisses, nx.nxTotal AS nxTotal,
           jobs.jobsPassed AS jobsPassed, jobs.jobsFailed AS jobsFailed
    FROM recent
    LEFT JOIN cache USING (RUN_ID)
    LEFT JOIN nx USING (RUN_ID)
    LEFT JOIN jobs USING (RUN_ID)
    LEFT JOIN dates USING (RUN_ID)
    ORDER BY CAST(RUN_ID AS INTEGER) DESC";

const DASHBOARD_JOBS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_JOBS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), job_cache AS (
        SELECT RUN_ID, JOB,
               SUM(CASE WHEN PHASE = 'restore' AND OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
               SUM(CASE WHEN PHASE = 'restore' AND OUTCOME IN ('ok', 'miss', 'timeout', 'error') THEN 1 ELSE 0 END) AS attempts
        FROM latest_runs JOIN CI_CACHE_EVENTS USING (RUN_ID)
        GROUP BY RUN_ID, JOB
    ), job_nx AS (
        SELECT RUN_ID, COALESCE(NULLIF(GH_JOB, ''), JOB) AS JOB,
               SUM(CASE WHEN OUTCOME = 'hit' THEN 1 ELSE 0 END) AS hits,
               COUNT(*) AS total
        FROM latest_runs JOIN NX_TASKS USING (RUN_ID)
        GROUP BY RUN_ID, COALESCE(NULLIF(GH_JOB, ''), JOB)
    ), slow_step AS (
        SELECT RUN_ID, JOB, STEP, DURATION_S,
               ROW_NUMBER() OVER (PARTITION BY RUN_ID, JOB ORDER BY DURATION_S DESC) AS rank
        FROM latest_runs JOIN CI_STEPS USING (RUN_ID)
        WHERE DURATION_S >= 5
    )
    SELECT j.RUN_ID AS runId, j.JOB AS job, j.CONCLUSION AS conclusion,
           j.SECS AS secs, j.QUEUED_S AS queuedS,
           CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN j.STEP END AS failedStep,
           CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN substr(j.EXCERPT, 1, 400) END AS excerpt,
           r.CPU_AVG AS cpuAvg, r.CPU_MAX AS cpuMax,
           r.MEM_PEAK_MB AS memPeakMb, r.MEM_TOTAL_MB AS memTotalMb,
           r.IDLE_S AS idleS, r.SATURATED_S AS saturatedS,
           jc.hits AS cacheHits, jc.attempts AS cacheAttempts,
           jn.hits AS nxHits, jn.total AS nxTotal,
           ss.STEP AS slowestStep, ss.DURATION_S AS slowestStepS
    FROM latest_runs
    JOIN CI_JOBS j USING (RUN_ID)
    LEFT JOIN CI_JOB_RESOURCES r ON r.RUN_ID = j.RUN_ID AND r.JOB = j.JOB
    LEFT JOIN job_cache jc ON jc.RUN_ID = j.RUN_ID AND jc.JOB = j.JOB
    LEFT JOIN job_nx jn ON jn.RUN_ID = j.RUN_ID AND jn.JOB = j.JOB
    LEFT JOIN slow_step ss ON ss.RUN_ID = j.RUN_ID AND ss.JOB = j.JOB AND ss.rank = 1
    ORDER BY CAST(j.RUN_ID AS INTEGER) DESC, j.SECS DESC";

const DASHBOARD_CACHE_LAYERS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_CACHE_EVENTS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT e.RUN_ID AS runId, e.LAYER AS layer,
           SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
           SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME = 'miss' THEN 1 ELSE 0 END) AS misses,
           SUM(CASE WHEN e.PHASE = 'save' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS puts,
           SUM(CASE WHEN e.OUTCOME IN ('error', 'timeout') THEN 1 ELSE 0 END) AS errors,
           AVG(CASE WHEN e.PHASE = 'restore' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS avgGetMs,
           MAX(CASE WHEN e.PHASE = 'restore' THEN e.DURATION_MS END) AS maxGetMs,
           AVG(CASE WHEN e.PHASE = 'save' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS avgPutMs,
           COALESCE(SUM(e.SIZE_BYTES), 0) AS bytes
    FROM latest_runs JOIN CI_CACHE_EVENTS e USING (RUN_ID)
    GROUP BY e.RUN_ID, e.LAYER
    ORDER BY CAST(e.RUN_ID AS INTEGER) DESC, (hits + misses + puts) DESC";

const DASHBOARD_NX_MISSES: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM NX_TASKS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT n.RUN_ID AS runId,
           COALESCE(NULLIF(n.GH_JOB, ''), n.JOB) AS job,
           COALESCE(n.MISS_REASON, 'unknown') AS reason,
           COUNT(*) AS count
    FROM latest_runs JOIN NX_TASKS n USING (RUN_ID)
    WHERE n.OUTCOME = 'ran'
    GROUP BY n.RUN_ID, COALESCE(NULLIF(n.GH_JOB, ''), n.JOB), COALESCE(n.MISS_REASON, 'unknown')
    ORDER BY CAST(n.RUN_ID AS INTEGER) DESC, count DESC";

const DASHBOARD_SLOW_STEPS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_STEPS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), ranked AS (
        SELECT s.RUN_ID AS runId, s.JOB AS job, s.STEP AS step, s.DURATION_S AS durationS, s.CONCLUSION AS conclusion,
               ROW_NUMBER() OVER (PARTITION BY s.RUN_ID ORDER BY s.DURATION_S DESC) AS rank
        FROM latest_runs JOIN CI_STEPS s USING (RUN_ID)
        WHERE s.DURATION_S >= 1
    )
    SELECT runId, job, step, durationS, conclusion
    FROM ranked WHERE rank <= 60
    ORDER BY CAST(runId AS INTEGER) DESC, durationS DESC";

const DASHBOARD_COMMANDS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_COMMANDS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT c.RUN_ID AS runId, c.JOB AS job, c.STEP_NO AS stepNo, c.SEQ AS seq,
           c.PARENT_STEP AS parentStep, c.COMMAND AS command,
           c.CATEGORY AS category, c.SUBCATEGORY AS subcategory,
           c.SOURCE AS source, c.DURATION_MS AS durationMs, c.OUTCOME AS outcome
    FROM latest_runs JOIN CI_COMMANDS c USING (RUN_ID)
    WHERE c.DURATION_MS >= 100
    ORDER BY CAST(c.RUN_ID AS INTEGER) DESC, c.DURATION_MS DESC
    LIMIT 2500";

const DASHBOARD_NX_TASKS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM NX_TASKS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), ranked AS (
        SELECT n.RUN_ID AS runId,
               COALESCE(NULLIF(n.GH_JOB, ''), n.JOB) AS job,
               n.TASK AS task,
               n.OUTCOME AS outcome,
               n.MS AS ms,
               n.PASSED != 0 AS passed,
               n.MISS_REASON AS missReason,
               ROW_NUMBER() OVER (PARTITION BY n.RUN_ID ORDER BY n.PASSED ASC, n.MS DESC) AS rank
        FROM latest_runs JOIN NX_TASKS n USING (RUN_ID)
    )
    SELECT runId, job, task, outcome, ms, passed, missReason
    FROM ranked WHERE rank <= 60
    ORDER BY CAST(runId AS INTEGER) DESC, passed ASC, ms DESC";

const DASHBOARD_FRAMES: &str = "
    WITH points AS (
        SELECT strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) AS recordedAt,
               CASE WHEN CI_RUN <> '' AND CI_RUN NOT GLOB '*[^0-9]*' THEN CI_RUN END AS runId,
               CASE WHEN SOURCE = 'ci' THEN 'redroid' ELSE 'ios-simulator' END AS lane,
               JOURNEY AS journey, VERSION AS journeyVersion,
               METRIC AS metric, MEDIAN AS value, SAMPLE_COUNT AS sampleCount,
               ROW_NUMBER() OVER (PARTITION BY JOURNEY, SOURCE, VERSION, METRIC ORDER BY RECORDED_AT DESC) AS point
        FROM APP_FRAME_METRICS
        WHERE JOURNEY <> '' AND (
            (SOURCE = 'ci' AND PLATFORM = 'android'
              AND METRIC IN ('android.frames', 'android.jankyPct', 'android.frameP95Ms', 'android.frameP99Ms'))
            OR (SOURCE = 'local' AND PLATFORM = 'ios'
              AND SAMPLE_COUNT >= 3 AND METRIC IN ('ios.capturedFrames', 'ios.captureGapP95Ms'))
        )
    )
    SELECT recordedAt, runId, lane, journey, journeyVersion, metric, value, sampleCount
    FROM points WHERE point <= 90 AND recordedAt IS NOT NULL
    ORDER BY recordedAt DESC LIMIT 2400";

const DASHBOARD_REACT: &str = "
    SELECT runId, recordedAt, skin, screen, interaction, commits, maxCommits FROM (
        SELECT RUN_ID AS runId, strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) AS recordedAt,
               SKIN AS skin, 'tamil-review' AS screen, INTERACTION AS interaction,
               COMMITS AS commits, NULL AS maxCommits
        FROM APP_REACT_METRICS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
          AND strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) IS NOT NULL
          AND SKIN IN ('tamagui', 'orca') AND INTERACTION IN ('open', 'reveal')
        UNION ALL
        SELECT RUN_ID AS runId, strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) AS recordedAt,
               SKIN AS skin, SCREEN AS screen, INTERACTION AS interaction,
               COMMITS AS commits, MAX_COMMITS AS maxCommits
        FROM APP_SCREEN_COMMITS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
          AND strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) IS NOT NULL
          AND SKIN IN ('tamagui', 'orca')
    )
    ORDER BY recordedAt DESC LIMIT 2400";

fn record_react(path: &str) -> Result<Value, String> {
    let source = std::fs::read(path).map_err(|error| error.to_string())?;
    let report: Value = serde_json::from_slice(&source).map_err(|error| error.to_string())?;
    let run = std::env::var("GITHUB_RUN_ID").map_err(|_| "GITHUB_RUN_ID is required")?;
    if run.is_empty() || !run.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("GITHUB_RUN_ID must be numeric".into());
    }
    let skin = report["skin"].as_str().filter(|skin| matches!(*skin, "tamagui" | "orca")).ok_or("unsupported React skin")?;
    if report["schemaVersion"] != 1 {
        return Err("unsupported React performance report".into());
    }
    let db_path = ci_db::local_path().ok_or("a job-local CI database is required")?;
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut conn = ci_db::Connection::open(db_path).map_err(|error| error.to_string())?;
    ci_db::ensure_ledger(&conn)?;
    let tx = conn.transaction().map_err(|error| error.to_string())?;
    if report["kind"] == "screens" {
        let screens = report["screens"].as_array().filter(|rows| !rows.is_empty()).ok_or("screen commit rows are required")?;
        let mut count = 0usize;
        for row in screens {
            let screen = row["screen"].as_str().filter(|s| !s.is_empty()).ok_or("screen name is required")?;
            let interaction = row["interaction"].as_str().filter(|s| !s.is_empty()).unwrap_or("mount");
            let commits = row["commits"].as_i64().filter(|c| *c >= 0).ok_or("commits must be non-negative")?;
            let max_commits = row["maxCommits"].as_i64();
            tx.execute(
                "INSERT OR REPLACE INTO APP_SCREEN_COMMITS VALUES (?1, datetime('now'), ?2, ?3, ?4, ?5, ?6)",
                (&run, skin, screen, interaction, commits, max_commits),
            ).map_err(|error| error.to_string())?;
            count += 1;
        }
        tx.commit().map_err(|error| error.to_string())?;
        return Ok(json!({ "ok": true, "skin": skin, "screens": count }));
    }
    let interactions = report["interactions"].as_array().filter(|rows| rows.len() == 2).ok_or("two interactions are required")?;
    if report["journey"] != "tamil-review" {
        return Err("unsupported React performance report".into());
    }
    for (row, interaction) in interactions.iter().zip(["open", "reveal"]) {
        let count = row["commits"].as_i64().filter(|count| *count > 0).ok_or("missing screen commits")?;
        if row["interaction"] != interaction || !row["componentRenders"].is_object() {
            return Err("invalid React interaction row".into());
        }
        tx.execute(
            "INSERT OR IGNORE INTO APP_REACT_METRICS VALUES (?1, datetime('now'), ?2, ?3, ?4, ?5)",
            (&run, skin, interaction, count, row["componentRenders"].to_string()),
        ).map_err(|error| error.to_string())?;
    }
    tx.commit().map_err(|error| error.to_string())?;
    Ok(json!({ "ok": true, "skin": skin }))
}

fn has_table(conn: &wf_bucket::ci_db::Connection, name: &str) -> Result<bool, String> {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)", [name], |row| row.get(0))
        .map_err(|error| error.to_string())
}

/// Screen timings and data-call latencies per run, from the rollup the measurement database keeps (`span_rollup`): FCP and LCP of each screen,
/// and the p50, p95 and max of each HTTP and data call, for the newest 60 runs. The latest 60 runs keep the query small as the history grows.
const DASHBOARD_TRACES: &str = "
    SELECT r.revision AS sha, strftime('%Y-%m-%dT%H:%M:%fZ', r.started) AS recordedAt, r.profile AS profile, r.suite AS suite,
           u.name AS name, u.screen AS screen, u.calls AS calls, u.p50_ms AS p50Ms, u.p95_ms AS p95Ms, u.max_ms AS maxMs
    FROM span_rollup u JOIN runs r ON r.id = u.run_id
    WHERE r.id IN (SELECT id FROM runs ORDER BY started DESC, rowid DESC LIMIT 60)
      AND (u.name IN ('ui.fcp', 'ui.lcp') OR u.name LIKE 'http.client %' OR u.name LIKE 'db.%')
    ORDER BY r.started DESC, u.name, u.screen";

/// The rollup rows of the committed measurement database, which is sealed in git when the seal filter is on: it is opened with `CI_DB_KEY`.
fn traces() -> Result<Vec<Value>, String> {
    let path = wf_bucket::frame_history::committed_database();
    let Ok(bytes) = std::fs::read(&path) else { return Ok(Vec::new()) };
    let key = if wf_bucket::seal_filter::is_sealed(&bytes) { Some(ci_db::key()?) } else { None };
    let (plain, reason) = wf_bucket::seal_filter::smudge(key.as_ref(), &bytes);
    if let Some(reason) = reason {
        return Err(format!("{}: {reason}", path.display()));
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let copy = dir.path().join("history.sqlite");
    std::fs::write(&copy, plain).map_err(|e| e.to_string())?;
    let conn = ci_db::Connection::open(&copy).map_err(|e| e.to_string())?;
    if !has_table(&conn, "span_rollup")? || !has_table(&conn, "runs")? {
        return Ok(Vec::new());
    }
    ci_db::query(&conn, DASHBOARD_TRACES)
}

fn dashboard(work: Working) -> Result<Value, String> {
    let conn = work.connect()?;
    ci_db::ensure_ledger(&conn)?;
    let tests = if has_table(&conn, "TEST_RESULTS")? {
        ci_db::query(&conn, "
            WITH latest_runs AS (
                SELECT DISTINCT RUN_ID FROM TEST_RESULTS
                WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
                ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
            )
            SELECT t.RUN_ID AS runId, t.HARNESS AS harness, t.PLATFORM AS platform,
                   COUNT(*) AS units,
                   SUM(CASE WHEN lower(COALESCE(t.VERDICT,'')) IN ('fail','failed','error') THEN 1 ELSE 0 END) AS failedUnits,
                   SUM(COALESCE(t.TESTS_TOTAL, 0)) AS testsTotal,
                   SUM(COALESCE(t.TESTS_FAILED, 0)) AS testsFailed,
                   SUM(COALESCE(t.WARNINGS, 0)) AS warnings,
                   SUM(COALESCE(t.DURATION_S, 0)) AS durationS
            FROM latest_runs JOIN TEST_RESULTS t USING (RUN_ID)
            GROUP BY t.RUN_ID, t.HARNESS, t.PLATFORM
            ORDER BY CAST(t.RUN_ID AS INTEGER) DESC, t.HARNESS, t.PLATFORM")?
    } else {
        Vec::new()
    };
    // a history that cannot be read leaves the section empty and says why; the rest of the dashboard still builds
    let traces = match traces() {
        Ok(rows) => (rows, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    Ok(json!({
        "ok": true,
        "schemaVersion": 1,
        "runs": ci_db::query(&conn, DASHBOARD_RUNS)?,
        "jobs": ci_db::query(&conn, DASHBOARD_JOBS)?,
        "cacheLayers": ci_db::query(&conn, DASHBOARD_CACHE_LAYERS)?,
        "nxMisses": ci_db::query(&conn, DASHBOARD_NX_MISSES)?,
        "slowSteps": ci_db::query(&conn, DASHBOARD_SLOW_STEPS)?,
        "commands": ci_db::query(&conn, DASHBOARD_COMMANDS)?,
        "nxTasks": ci_db::query(&conn, DASHBOARD_NX_TASKS)?,
        "tests": tests,
        "frames": ci_db::query(&conn, DASHBOARD_FRAMES)?,
        "traces": traces.0,
        "tracesError": traces.1,
        "react": ci_db::query(&conn, DASHBOARD_REACT)?,
        "suggestions": ci_db::query(&conn, "SELECT RUN_ID AS runId, BASELINE_RUN_ID AS baselineRunId, SUGGESTION AS text
            FROM CI_DASHBOARD_SUGGESTIONS WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
              AND BASELINE_RUN_ID <> '' AND BASELINE_RUN_ID NOT GLOB '*[^0-9]*'
            ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 12")?,
    }))
}

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    let mut rest = rest.to_vec();
    let sealed_file = match take(&mut rest, "--sealed-file") {
        Ok(v) => v,
        Err(e) => return Some(fail(e, "wf ci db --help")),
    };
    Some(match verb.as_str() {
        "merge" => {
            if rest.is_empty() {
                return Some(fail("merge wants the jobs' database files", "wf ci db merge <rows.sqlite>..."));
            }
            let merge = || working(&sealed_file).and_then(|work| {
                let conn = work.connect()?;
                let mut merged = 0;
                let mut skipped = Vec::new();
                for file in rest.iter().filter(|f| std::path::Path::new(f).is_file()) {
                    match ci_db::merge(&conn, std::path::Path::new(file)) {
                        Ok(n) => merged += n,
                        Err(e) => skipped.push(json!({ "file": file, "error": e })),
                    }
                }
                // each task that ran in the merged runs gets its reason now, with the whole history in the database
                let mut runs: Vec<String> = rest.iter().flat_map(|f| crate::infrastructure::ci_cache_misses::runs_of(std::path::Path::new(f))).collect();
                runs.sort();
                runs.dedup();
                let mut classified = 0;
                let mut unclassified = Vec::new();
                for run in &runs {
                    match wf_bucket::miss_reason::classify_db(&conn, Some(run), true) {
                        Ok(rows) => classified += rows.len(),
                        Err(e) => unclassified.push(json!({ "run": run, "error": e })),
                    }
                }
                drop(conn);
                let published = save(&work, &sealed_file, &format!("ci db: {merged} rows"))?;
                Ok(json!({ "ok": true, "merged": merged, "skipped": skipped, "classified": classified, "unclassified": unclassified, "published": published }))
            });
            let mut outcome = merge();
            for _ in 0..2 {
                if !outcome.as_ref().is_err_and(|error| error.contains("changed while preparing the update")) {
                    break;
                }
                outcome = merge();
            }
            match outcome {
                Ok(out) => {
                    println!("{out}");
                    0
                }
                Err(e) => fail(e, "check CI_DB_KEY and that the state ref is reachable"),
            }
        }
        "record" => {
            let (Some(table), Some(row)) = (rest.first(), rest.get(1)) else {
                return Some(fail("record wants a table and a JSON object", "wf ci db record TEST_RESULTS '{\"suite\":\"flow\"}'"));
            };
            let row: Map<String, Value> = match serde_json::from_str::<Value>(row) {
                Ok(Value::Object(map)) => map,
                _ => return Some(fail("the row is not a JSON object", "wf ci db record <table> '<json object>'")),
            };
            match ci_db::record(table, &row) {
                Ok(recorded) => {
                    println!("{}", json!({ "ok": true, "recorded": recorded, "path": ci_db::local_path().map(|p| p.display().to_string()) }));
                    0
                }
                Err(e) => fail(e, "the tables are TEST_RESULTS, WF_USAGE and HEALTH_REPORTS"),
            }
        }
        "dashboard" if rest.is_empty() => {
            match working(&sealed_file).and_then(dashboard) {
                Ok(snapshot) => {
                    println!("{snapshot}");
                    0
                }
                Err(e) => fail(e, "check CI_DB_KEY and that the state ref is reachable"),
            }
        }
        "record-react" if rest.len() == 1 => {
            match record_react(&rest[0]) {
                Ok(recorded) => {
                    println!("{recorded}");
                    0
                }
                Err(e) => fail(e, "check the React performance report and job-local CI database"),
            }
        }
        "suggest" if rest.len() == 1 => {
            match working(&sealed_file).and_then(|work| crate::infrastructure::ci_dashboard_suggest::record(work, &rest[0])) {
                Ok(result) => {
                    println!("{result}");
                    0
                }
                Err(e) => fail(e, "check the OpenCode route and CI ledger"),
            }
        }
        "query" => {
            let Some(statement) = rest.first() else { return Some(fail("query wants one SQL statement", "wf ci db query 'SELECT COUNT(*) FROM CI_JOBS'")) };
            match working(&sealed_file).and_then(|work| ci_db::query(&work.connect()?, statement)) {
                Ok(rows) => {
                    println!("{}", json!({ "ok": true, "rows": rows }));
                    0
                }
                Err(e) => fail(e, "check the statement and CI_DB_KEY"),
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_private_ledger_values_when_dashboard_is_exported_then_only_public_measurements_are_present() {
        let work = Working::from_sealed([1; 32], None).unwrap();
        let conn = work.connect().unwrap();
        ci_db::ensure_ledger(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO APP_REACT_METRICS VALUES ('123','2026-12-03T00:00:00Z','orca','reveal',5,'private-component');
             INSERT INTO APP_SCREEN_COMMITS VALUES ('124','2026-12-04T00:00:00Z','tamagui','home','mount',2,3);
             INSERT INTO APP_FRAME_METRICS VALUES
               ('private-key','2026-12-03T00:00:00Z','private-sha',NULL,'local','ios','private-device','tamil-review',2,
                'ios.captureGapP95Ms','ms',3,35,34,36,'private-samples',NULL,'private-build'),
               ('private-home','2026-12-04T00:00:00Z','private-sha',NULL,'local','ios','private-device','home',1,
                'ios.captureGapP95Ms','ms',3,22,20,25,'private-samples',NULL,'private-build'),
               ('private-control','2026-12-03T00:01:00Z','private-sha',NULL,'local','ios','private-device','tamil-review',2,
                'ios.captureGapP95Ms','ms',1,37,37,37,'private-samples',NULL,'private-build'),
               ('private-memory','2026-12-03T00:00:00Z','private-sha',NULL,'local','ios','private-device','tamil-review',2,
                'ios.loopGrowthBytes','bytes',3,1,1,1,'private-samples','private-memory','private-build');",
        ).unwrap();
        drop(conn);
        let reopened = Working::from_sealed([1; 32], Some(work.sealed().unwrap())).unwrap();
        let snapshot = dashboard(reopened).unwrap();
        assert_eq!(snapshot["frames"].as_array().unwrap().len(), 2);
        let journeys: Vec<_> = snapshot["frames"].as_array().unwrap().iter().map(|f| f["journey"].as_str().unwrap()).collect();
        assert!(journeys.contains(&"tamil-review") && journeys.contains(&"home"));
        assert_eq!(snapshot["react"].as_array().unwrap().len(), 2);
        assert!(!snapshot.to_string().contains("private-"));
        assert!(!snapshot.to_string().contains("GrowthBytes"));
    }

    #[test]
    fn given_ci_run_telemetry_when_dashboard_is_exported_then_cache_jobs_steps_and_failures_appear() {
        let work = Working::from_sealed([1; 32], None).unwrap();
        let conn = work.connect().unwrap();
        ci_db::ensure_ledger(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO CI_RUN_PROFILE VALUES ('500','cli_core+lint+pre-release-testing',315,620,4,2.1,24,12,4,'flow-tests',240,0.49);
             INSERT INTO CI_JOBS (RUN_ID, SHA, TS, KIND, JOB, SECS, QUEUED, CONCLUSION, STARTED, GROUP_KEY, STEP, EXCERPT, QUEUED_S, RUNNER)
             VALUES ('500','abc',1733270000,'core','flow-tests',240,0,'failure',1733270000,'g','Flow tests','panicked at src/lib.rs:42',10,'private-runner');
             INSERT INTO CI_JOB_RESOURCES (RUN_ID, JOB, WORKFLOW, RUNNER, CORES, SAMPLES, CPU_AVG, CPU_P95, CPU_MAX, MEM_AVG_MB, MEM_PEAK_MB, MEM_TOTAL_MB, IDLE_S, SATURATED_S)
             VALUES ('500','flow-tests','cli-core','private-runner',4,12,68.5,95.0,99.0,1800,2400,8000,15,40);
             INSERT INTO CI_STEPS VALUES ('500','flow-tests',1,'Run flow tests',100,320,220,'failure');
             INSERT INTO CI_COMMANDS VALUES ('500','flow-tests',3,1,'Run ./.github/actions/setup-job','rustup toolchain install','setup','toolchain-rust','gh-log-group',1000,9500,8500,'success');
             INSERT INTO CI_CACHE_EVENTS (RUN_ID, TS, ATTEMPT, WORKFLOW, JOB, STAGE, SHARD, LAYER, PHASE, KEY_REQUESTED, KEY_MATCHED, MATCH_KIND, SIZE_BYTES, DURATION_MS, OUTCOME)
             VALUES ('500',1,'1','cli-core','flow-tests','flow','1','nx','restore','private-req','private-match','exact',1024,420,'ok');
             INSERT INTO NX_TASKS (RUN_ID, SHA, TS, JOB, TASK, HASH, OUTCOME, MS, PASSED, GH_JOB, MISS_REASON)
             VALUES ('500','abc',1,'flow-tests','cli:flow','h1','ran',220000,0,'flow-tests','never-stored');",
        ).unwrap();
        drop(conn);
        let reopened = Working::from_sealed([1; 32], Some(work.sealed().unwrap())).unwrap();
        let snapshot = dashboard(reopened).unwrap();
        assert_eq!(snapshot["runs"][0]["workflow"], "cli-core");
        assert_eq!(snapshot["runs"][0]["criticalPathJob"], "flow-tests");
        assert_eq!(snapshot["runs"][0]["cacheHits"], 1);
        assert_eq!(snapshot["runs"][0]["nxMisses"], 1);
        assert_eq!(snapshot["jobs"][0]["failedStep"], "Flow tests");
        assert!(snapshot["jobs"][0]["excerpt"].as_str().unwrap().contains("panicked at"));
        assert_eq!(snapshot["cacheLayers"][0]["layer"], "nx");
        assert_eq!(snapshot["nxMisses"][0]["job"], "flow-tests");
        assert_eq!(snapshot["nxMisses"][0]["reason"], "never-stored");
        assert_eq!(snapshot["slowSteps"][0]["step"], "Run flow tests");
        assert_eq!(snapshot["commands"][0]["command"], "rustup toolchain install");
        assert_eq!(snapshot["commands"][0]["category"], "setup");
        assert_eq!(snapshot["commands"][0]["subcategory"], "toolchain-rust");
        assert_eq!(snapshot["nxTasks"][0]["task"], "cli:flow");
        assert!(!snapshot.to_string().contains("private-"));
    }
}
