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
        FROM CI_RUN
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
        FROM recent JOIN CI_CACHE_EVENT e USING (RUN_ID)
        GROUP BY e.RUN_ID
    ), nx AS (
        SELECT n.RUN_ID,
               SUM(CASE WHEN n.OUTCOME = 'hit' THEN 1 ELSE 0 END) AS nxHits,
               SUM(CASE WHEN n.OUTCOME = 'ran' THEN 1 ELSE 0 END) AS nxMisses,
               COUNT(*) AS nxTotal
        FROM recent JOIN CI_TASK n USING (RUN_ID)
        GROUP BY n.RUN_ID
    ), jobs AS (
        SELECT j.RUN_ID,
               SUM(CASE WHEN j.CONCLUSION = 'success' THEN 1 ELSE 0 END) AS jobsPassed,
               SUM(CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN 1 ELSE 0 END) AS jobsFailed
        FROM recent JOIN CI_JOB j USING (RUN_ID)
        WHERE j.SHA <> ''
        GROUP BY j.RUN_ID
    ), dates AS (
        SELECT j.RUN_ID, MIN(j.STARTED) AS started
        FROM recent JOIN CI_JOB j USING (RUN_ID)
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
        SELECT DISTINCT RUN_ID FROM CI_JOB
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), job_cache AS (
        SELECT RUN_ID, JOB,
               SUM(CASE WHEN PHASE = 'restore' AND OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
               SUM(CASE WHEN PHASE = 'restore' AND OUTCOME IN ('ok', 'miss', 'timeout', 'error') THEN 1 ELSE 0 END) AS attempts
        FROM latest_runs JOIN CI_CACHE_EVENT USING (RUN_ID)
        GROUP BY RUN_ID, JOB
    ), job_nx AS (
        SELECT RUN_ID, COALESCE(NULLIF(GH_JOB, ''), JOB) AS JOB,
               SUM(CASE WHEN OUTCOME = 'hit' THEN 1 ELSE 0 END) AS hits,
               COUNT(*) AS total
        FROM latest_runs JOIN CI_TASK USING (RUN_ID)
        GROUP BY RUN_ID, COALESCE(NULLIF(GH_JOB, ''), JOB)
    ), slow_step AS (
        SELECT RUN_ID, JOB, STEP, DURATION_S,
               ROW_NUMBER() OVER (PARTITION BY RUN_ID, JOB ORDER BY DURATION_S DESC) AS rank
        FROM latest_runs JOIN CI_STEP USING (RUN_ID)
        WHERE DURATION_S >= 5
    )
    SELECT j.RUN_ID AS runId, j.JOB AS job, j.CONCLUSION AS conclusion,
           j.SECS AS secs, j.QUEUED_S AS queuedS,
           CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN j.STEP END AS failedStep,
           CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN substr(j.EXCERPT, 1, 400) END AS excerpt,
           j.CPU_AVG AS cpuAvg, j.CPU_MAX AS cpuMax,
           j.MEM_PEAK_MB AS memPeakMb, j.MEM_TOTAL_MB AS memTotalMb,
           j.IDLE_S AS idleS, j.SATURATED_S AS saturatedS,
           jc.hits AS cacheHits, jc.attempts AS cacheAttempts,
           jn.hits AS nxHits, jn.total AS nxTotal,
           ss.STEP AS slowestStep, ss.DURATION_S AS slowestStepS
    FROM latest_runs
    JOIN CI_JOB j USING (RUN_ID)
    LEFT JOIN job_cache jc ON jc.RUN_ID = j.RUN_ID AND jc.JOB = j.JOB
    LEFT JOIN job_nx jn ON jn.RUN_ID = j.RUN_ID AND jn.JOB = j.JOB
    LEFT JOIN slow_step ss ON ss.RUN_ID = j.RUN_ID AND ss.JOB = j.JOB AND ss.rank = 1
    WHERE j.SHA <> ''
    ORDER BY CAST(j.RUN_ID AS INTEGER) DESC, j.SECS DESC";

const DASHBOARD_CACHE_LAYERS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_CACHE_EVENT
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
    FROM latest_runs JOIN CI_CACHE_EVENT e USING (RUN_ID)
    GROUP BY e.RUN_ID, e.LAYER
    ORDER BY CAST(e.RUN_ID AS INTEGER) DESC, (hits + misses + puts) DESC";

const DASHBOARD_NX_MISSES: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_TASK
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT n.RUN_ID AS runId,
           COALESCE(NULLIF(n.GH_JOB, ''), n.JOB) AS job,
           COALESCE(n.MISS_REASON, 'unknown') AS reason,
           COUNT(*) AS count
    FROM latest_runs JOIN CI_TASK n USING (RUN_ID)
    WHERE n.OUTCOME = 'ran'
    GROUP BY n.RUN_ID, COALESCE(NULLIF(n.GH_JOB, ''), n.JOB), COALESCE(n.MISS_REASON, 'unknown')
    ORDER BY CAST(n.RUN_ID AS INTEGER) DESC, count DESC";

const DASHBOARD_SLOW_STEPS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_STEP
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), ranked AS (
        SELECT s.RUN_ID AS runId, s.JOB AS job, s.STEP AS step, s.DURATION_S AS durationS, s.CONCLUSION AS conclusion,
               ROW_NUMBER() OVER (PARTITION BY s.RUN_ID ORDER BY s.DURATION_S DESC) AS rank
        FROM latest_runs JOIN CI_STEP s USING (RUN_ID)
        WHERE s.DURATION_S >= 1
    )
    SELECT runId, job, step, durationS, conclusion
    FROM ranked WHERE rank <= 60
    ORDER BY CAST(runId AS INTEGER) DESC, durationS DESC";

const DASHBOARD_COMMANDS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_COMMAND
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT c.RUN_ID AS runId, c.JOB AS job, c.STEP_NO AS stepNo, c.SEQ AS seq,
           c.PARENT_STEP AS parentStep, c.COMMAND AS command,
           c.CATEGORY AS category, c.SUBCATEGORY AS subcategory,
           c.SOURCE AS source, c.DURATION_MS AS durationMs, c.OUTCOME AS outcome
    FROM latest_runs JOIN CI_COMMAND c USING (RUN_ID)
    WHERE c.DURATION_MS >= 100
    ORDER BY CAST(c.RUN_ID AS INTEGER) DESC, c.DURATION_MS DESC
    LIMIT 2500";

const DASHBOARD_CI_TASK: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_TASK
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
        FROM latest_runs JOIN CI_TASK n USING (RUN_ID)
    )
    SELECT runId, job, task, outcome, ms, passed, missReason
    FROM ranked WHERE rank <= 60
    ORDER BY CAST(runId AS INTEGER) DESC, passed ASC, ms DESC";

const FRAME_POINTS: u64 = 90;

/// The newest points of each frame metric the dashboard charts: the hosted Android run and the local iOS recording, as the dashboard names them.
fn dashboard_frames(path: &std::path::Path) -> Result<Vec<Value>, String> {
    use wf_bucket::frame_history::{self, FrameQuery};
    let lane = |source: &str, platform: &str, metrics: &[&str]| FrameQuery {
        source: Some(source.into()), platform: Some(platform.into()), metrics: metrics.iter().map(|m| m.to_string()).collect(), per_series: FRAME_POINTS, ..FrameQuery::default()
    };
    let mut points = frame_history::trend(&[path], &lane("ci", "android", &["android.frames", "android.jankyPct", "android.frameP95Ms", "android.frameP99Ms"]))?;
    points.extend(frame_history::trend(&[path], &lane("local", "ios", &["ios.capturedFrames", "ios.captureGapP95Ms"]))?.into_iter().filter(|p| p.metric.samples.len() >= 3));
    points.retain(|p| !p.run.journey.is_empty());
    points.sort_by(|a, b| (b.run.recorded_at, &b.run.id).cmp(&(a.run.recorded_at, &a.run.id)));
    let mut kept = std::collections::HashMap::new();
    points.retain(|p| {
        let seen = kept.entry((p.run.journey.clone(), p.run.source.clone(), p.run.journey_version, p.metric.name.clone())).or_insert(0u64);
        *seen += 1;
        *seen <= FRAME_POINTS
    });
    points.truncate(2400);
    Ok(points.into_iter().map(|p| json!({
        "recordedAt": frame_history::iso(p.run.recorded_at).replace('Z', ".000Z"),
        "runId": Some(p.run.ci_run_id.as_str()).filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())),
        "lane": if p.run.source == "ci" { "redroid" } else { "ios-simulator" },
        "journey": p.run.journey, "journeyVersion": p.run.journey_version,
        "metric": p.metric.name, "value": p.metric.median, "sampleCount": p.metric.samples.len(),
    })).collect())
}

/// The render counts of the CI runs the dashboard shows: the Tamil Review interactions and the per-screen commit counts, public numbers only (no component names).
fn dashboard_react(path: &std::path::Path) -> Result<Vec<Value>, String> {
    let points = wf_bucket::frame_history::profile_summaries(path, REACT_PLATFORM, 2400)?;
    Ok(points.into_iter().filter(|p| {
        let numeric = !p.run.ci_run_id.is_empty() && p.run.ci_run_id.bytes().all(|b| b.is_ascii_digit());
        let review = p.run.journey == REVIEW_JOURNEY;
        numeric && matches!(p.run.skin.as_deref(), Some("tamagui" | "orca")) && (!review || matches!(p.sample.interaction.as_str(), "open" | "reveal"))
    }).map(|p| json!({
        "runId": p.run.ci_run_id, "recordedAt": wf_bucket::frame_history::iso(p.run.recorded_at).replace('Z', ".000Z"), "skin": p.run.skin,
        "screen": p.sample.screen, "interaction": p.sample.interaction, "commits": p.sample.commits, "maxCommits": p.sample.max_commits,
    })).collect())
}

const REACT_PLATFORM: &str = "react";
const REVIEW_JOURNEY: &str = "tamil-review";

fn react_run(run: &str, skin: &str, journey: &str) -> wf_bucket::frame_history::PerfRun {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    wf_bucket::frame_history::PerfRun {
        id: format!("react/{run}/{skin}/{journey}"), ci_run_id: run.into(), job: "react-render-budgets".into(), journey: journey.into(), platform: REACT_PLATFORM.into(),
        device: "vitest".into(), skin: Some(skin.into()), app_sha: String::new(), boot_ms: None, outcome: "passed".into(), recorded_at: now,
        journey_version: 1, source: "ci".into(), profile: "vitest".into(), build_id: None,
    }
}

fn profile_row(run: &str, screen: &str, interaction: &str, component: &str, commits: i64, renders: i64, max_commits: Option<i64>) -> wf_bucket::frame_history::ProfileSample {
    wf_bucket::frame_history::ProfileSample { perf_run_id: run.into(), screen: screen.into(), interaction: interaction.into(), component: component.into(), commits, renders, actual_ms: None, max_commits }
}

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
    if report["kind"] == "screens" {
        let screens = report["screens"].as_array().filter(|rows| !rows.is_empty()).ok_or("screen commit rows are required")?;
        let run_id = react_run(&run, skin, "screens").id;
        let mut rows = Vec::new();
        for row in screens {
            let screen = row["screen"].as_str().filter(|s| !s.is_empty()).ok_or("screen name is required")?;
            let interaction = row["interaction"].as_str().filter(|s| !s.is_empty()).unwrap_or("mount");
            let commits = row["commits"].as_i64().filter(|c| *c >= 0).ok_or("commits must be non-negative")?;
            rows.push(profile_row(&run_id, screen, interaction, "", commits, 0, row["maxCommits"].as_i64()));
        }
        let count = rows.len();
        wf_bucket::frame_history::merge_profile(&db_path, react_run(&run, skin, "screens"), rows)?;
        return Ok(json!({ "ok": true, "skin": skin, "screens": count }));
    }
    let interactions = report["interactions"].as_array().filter(|rows| rows.len() == 2).ok_or("two interactions are required")?;
    if report["journey"] != REVIEW_JOURNEY {
        return Err("unsupported React performance report".into());
    }
    let run_row = react_run(&run, skin, REVIEW_JOURNEY);
    let mut profile = Vec::new();
    for (row, interaction) in interactions.iter().zip(["open", "reveal"]) {
        let count = row["commits"].as_i64().filter(|count| *count > 0).ok_or("missing screen commits")?;
        let Some(renders) = row["componentRenders"].as_object().filter(|_| row["interaction"] == interaction) else {
            return Err("invalid React interaction row".into());
        };
        profile.push(profile_row(&run_row.id, REVIEW_JOURNEY, interaction, "", count, 0, None));
        profile.extend(renders.iter().map(|(component, n)| profile_row(&run_row.id, REVIEW_JOURNEY, interaction, component, 0, n.as_i64().unwrap_or(0), None)));
    }
    let report = wf_bucket::frame_history::PerfReport { run: run_row, frames: None, profile, resources: None, spans: vec![] };
    wf_bucket::frame_history::write_new(&db_path, &[report])?;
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
        "nxTasks": ci_db::query(&conn, DASHBOARD_CI_TASK)?,
        "tests": tests,
        "frames": dashboard_frames(&work.path)?,
        "traces": traces.0,
        "tracesError": traces.1,
        "react": dashboard_react(&work.path)?,
        "suggestions": ci_db::query(&conn, "SELECT RUN_ID AS runId, BASELINE_RUN_ID AS baselineRunId, SUGGESTION AS text
            FROM CI_RUN WHERE SUGGESTION IS NOT NULL AND RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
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
                    match wf_bucket::miss_reason::classify_db(&work.path, Some(run), true) {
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
            let Some(statement) = rest.first() else { return Some(fail("query wants one SQL statement", "wf ci db query 'SELECT COUNT(*) FROM CI_JOB'")) };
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
        use wf_bucket::frame_history::{merge_profile, write_new, FrameSeries, MetricSeries, PerfReport};
        let frame_run = |id: &str, at: &str, journey: &str, version: i64, metric: &str, samples: Vec<f64>, memory: Option<&str>| {
            let mut run = react_run("0", "tamagui", journey);
            (run.id, run.ci_run_id, run.platform, run.skin, run.source) = (id.into(), String::new(), "ios".into(), None, "local".into());
            (run.device, run.profile, run.app_sha, run.build_id, run.journey_version) = ("private-device".into(), "private-device".into(), "private-sha".into(), Some("private-build".into()), version);
            run.recorded_at = wf_bucket::frame_history::epoch(at).unwrap();
            let median = samples[samples.len() / 2];
            let series = MetricSeries { name: metric.into(), unit: "ms".into(), median, min: median, max: median, samples };
            let frames = FrameSeries { perf_run_id: id.into(), frames: 0, janky_frames: 0, janky_pct: 0.0, p50_ms: 0.0, p95_ms: 0.0, p99_ms: 0.0, loop_growth_bytes: None, metrics: vec![series], memory_json: memory.map(String::from) };
            PerfReport { run, frames: Some(frames), profile: vec![], resources: None, spans: vec![] }
        };
        write_new(&work.path, &[
            frame_run("private-key", "2026-12-03T00:00:00Z", "tamil-review", 2, "ios.captureGapP95Ms", vec![34.0, 35.0, 36.0], None),
            frame_run("private-home", "2026-12-04T00:00:00Z", "home", 1, "ios.captureGapP95Ms", vec![20.0, 22.0, 25.0], None),
            frame_run("private-control", "2026-12-03T00:01:00Z", "tamil-review", 2, "ios.captureGapP95Ms", vec![37.0], None),
            frame_run("private-memory", "2026-12-03T00:00:00Z", "tamil-review", 2, "ios.loopGrowthBytes", vec![1.0, 1.0, 1.0], Some("private-memory")),
        ]).unwrap();
        let mut review = react_run("123", "orca", REVIEW_JOURNEY);
        review.recorded_at = wf_bucket::frame_history::epoch("2026-12-03T00:00:00Z").unwrap();
        let review_id = review.id.clone();
        merge_profile(&work.path, review, vec![
            profile_row(&review_id, REVIEW_JOURNEY, "reveal", "", 5, 0, None),
            profile_row(&review_id, REVIEW_JOURNEY, "reveal", "private-component", 0, 4, None),
        ]).unwrap();
        let mut screens = react_run("124", "tamagui", "screens");
        screens.recorded_at = wf_bucket::frame_history::epoch("2026-12-04T00:00:00Z").unwrap();
        let screens_id = screens.id.clone();
        merge_profile(&work.path, screens, vec![profile_row(&screens_id, "home", "mount", "", 2, 0, Some(3))]).unwrap();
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
        let path = &work.path;
        ci_db::record_run_profile_at(path, &ci_db::RunProfile { run: "500".into(), workflow: "cli_core+lint+pre-release-testing".into(), wall_s: 315.0, runner_s: 620.0, peak_jobs: 4, avg_jobs: 2.1, queue_s_total: 24.0, queue_s_max: 12.0, jobs: 4, critical_path_job: "flow-tests".into(), critical_path_s: 240.0, parallel_efficiency: 0.49 }).unwrap();
        let job = ci_db::JobRow { run: "500".into(), sha: "abc".into(), ts: 1_733_270_000, kind: "core".into(), job: "flow-tests".into(), secs: 240, queued: 0, conclusion: Some("failure".into()), started: Some(1_733_270_000), group_key: Some("g".into()), step: Some("Flow tests".into()), excerpt: Some("panicked at src/lib.rs:42".into()), queued_s: Some(10), runner: Some("private-runner".into()) };
        ci_db::record_jobs_at(path, &[job]).unwrap();
        let resources = ci_db::JobResources { run: "500".into(), job: "flow-tests".into(), workflow: "cli-core".into(), runner: "private-runner".into(), cores: 4, samples: 12, cpu_avg: 68.5, cpu_p95: 95.0, cpu_max: 99.0, mem_avg_mb: 1800.0, mem_peak_mb: 2400.0, mem_total_mb: 8000.0, idle_s: 15.0, saturated_s: 40.0, ..Default::default() };
        ci_db::record_job_resources_at(path, &[resources]).unwrap();
        ci_db::record_steps_at(path, &[ci_db::StepRow { run: "500".into(), job: "flow-tests".into(), step_no: 1, step: "Run flow tests".into(), started: Some(100), completed: Some(320), duration_s: Some(220), conclusion: Some("failure".into()) }]).unwrap();
        let command = ci_db::CommandRow { run: "500".into(), job: "flow-tests".into(), step_no: 3, seq: 1, parent_step: "Run ./.github/actions/setup-job".into(), command: "rustup toolchain install".into(), category: "setup".into(), subcategory: "toolchain-rust".into(), source: "gh-log-group".into(), started_ms: Some(1000), ended_ms: Some(9500), duration_ms: 8500, outcome: Some("success".into()) };
        ci_db::record_commands_at(path, &[command]).unwrap();
        conn.execute_batch(
            "INSERT INTO CI_CACHE_EVENT (RUN_ID, TS, ATTEMPT, WORKFLOW, JOB, STAGE, SHARD, LAYER, PHASE, KEY_REQUESTED, KEY_MATCHED, MATCH_KIND, SIZE_BYTES, DURATION_MS, OUTCOME)
             VALUES ('500',1,'1','cli-core','flow-tests','flow','1','nx','restore','private-req','private-match','exact',1024,420,'ok');
             INSERT INTO CI_TASK (RUN_ID, SHA, TS, JOB, TASK, HASH, OUTCOME, MS, PASSED, GH_JOB, MISS_REASON)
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
