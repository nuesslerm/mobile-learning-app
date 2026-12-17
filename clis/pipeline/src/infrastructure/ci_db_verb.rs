//! `wf ci db merge|record|query`: the CI database of `wf_bucket::ci_db`, which keeps what CI used to send to HEALTH_RPT. `merge` folds the
//! jobs' local files into a working copy of the Postgres copy and sends the new rows back (the report job), `record` adds one JSON row to the
//! job's local file, and `query` runs one SQL statement on a working copy. `--db-file <path>` uses a plain SQLite file instead of Postgres (tests).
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

fn working(db_file: &Option<String>) -> Result<Working, String> {
    match db_file {
        None => Working::fetch(),
        Some(path) if std::path::Path::new(path).is_file() => Working::from_file(std::path::Path::new(path)),
        Some(_) => Working::detached(),
    }
}

/// The rows a read-only statement returns from a working copy of the Postgres copy.
pub(crate) fn rows(statement: &str) -> Result<Vec<Value>, String> {
    working(&None).and_then(|work| ci_db::query_file(&work.path, statement))
}

/// Rows per table of the database, so a merge can say exactly what it added and dropped.
fn row_counts(conn: &ci_db::Connection) -> Result<std::collections::BTreeMap<String, i64>, String> {
    let mut counts = std::collections::BTreeMap::new();
    for table in conn.query("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")? {
        let Some(name) = table["name"].as_str() else { continue };
        counts.insert(name.to_string(), conn.scalar(&format!("SELECT COUNT(*) FROM \"{name}\""), &[])?.as_i64().unwrap_or(0));
    }
    Ok(counts)
}

/// The commit message of a merge: what it merged, then each table's row change and the runs it covers.
fn merge_message(merged: usize, runs: &[String], before: &std::collections::BTreeMap<String, i64>, after: &std::collections::BTreeMap<String, i64>) -> String {
    let changes: Vec<String> = after.iter().filter_map(|(table, n)| {
        let was = before.get(table).copied().unwrap_or(0);
        (*n != was).then(|| format!("{table}: {was} -> {n} ({:+})", n - was))
    }).collect();
    let mut message = format!("ci db: {merged} rows from {} run(s)\n\n", runs.len());
    message.push_str(&format!("runs: {}\n", if runs.is_empty() { "none".to_string() } else { runs.join(", ") }));
    message.push_str(&if changes.is_empty() { "tables: no row changed\n".to_string() } else { format!("tables:\n  {}\n", changes.join("\n  ")) });
    message
}

/// The Postgres copies a run writes to: the one it reads (`WF_CI_PG_SOURCE`, default `SUPABASE_DB_URL`) and the mirrors (`WF_CI_PG_MIRRORS`, comma separated).
fn postgres_targets() -> Vec<String> {
    let source = std::env::var("WF_CI_PG_SOURCE").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "SUPABASE_DB_URL".into());
    let mirrors = std::env::var("WF_CI_PG_MIRRORS").unwrap_or_default();
    std::iter::once(source).chain(mirrors.split(',').filter(|m| !m.is_empty()).map(str::to_string)).collect()
}

/// Sends the merged runs' rows to the Postgres copies; with `--db-file` the working copy is written to that file instead (the test seam, never a CI path).
fn save(work: &Working, db_file: &Option<String>, message: &str, runs: &[String]) -> Result<Value, String> {
    if let Some(path) = db_file {
        work.connect()?.execute_batch("VACUUM")?;
        return std::fs::copy(&work.path, path).map(|_| Value::Null).map_err(|e| format!("{path}: {e}"));
    }
    let targets = postgres_targets();
    let sent: Vec<Value> = std::thread::scope(|scope| {
        let handles: Vec<_> = targets.iter().map(|t| scope.spawn(move || wf_bucket::ci_pg::load(work, t, 2, &[], runs))).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a Postgres load panicked".into()))).collect::<Result<_, _>>()
    })?;
    Ok(json!({ "postgres": targets, "message": message, "sent": sent }))
}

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
        "lane": if p.run.source == "ci" { "android" } else { "ios-simulator" },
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
    Ok(conn.scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)", &[json!(name)])? == json!(1))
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

fn dashboard_cache_telemetry(path: &std::path::Path) -> Result<Value, String> {
    let runs = ci_db::query_file(path, "SELECT RUN_ID AS runId FROM CI_RUN WHERE WORKFLOW = 'ci-compiled-graph' AND RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*' ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25")?;
    let mut rows = ci_db::query_file(path, "
        WITH recent AS (
            SELECT RUN_ID FROM CI_RUN WHERE WORKFLOW = 'ci-compiled-graph'
              AND RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
            ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
        )
        SELECT m.RUN_ID AS runId, m.METRIC AS metric, m.SCOPE AS scope, m.NAME AS name,
               SUM(m.VALUE) AS total, COUNT(*) AS samples,
               MIN(m.TS) AS firstAtMs, MAX(m.TS) AS lastAtMs
        FROM recent JOIN CI_METRIC m USING (RUN_ID)
        WHERE m.METRIC IN ('ci.cache.requests', 'ci.cache.store_requests', 'ci.cache.store_bytes')
        GROUP BY m.RUN_ID, m.METRIC, m.SCOPE, m.NAME
        ORDER BY CAST(m.RUN_ID AS INTEGER) DESC, m.METRIC, m.SCOPE, m.NAME LIMIT 5001")?;
    let truncated = rows.len() > 5000;
    rows.truncate(5000);
    Ok(json!({
        "schemaVersion": 1, "source": "CI_METRIC", "aggregation": "session-counters",
        "runIds": runs.iter().filter_map(|r| r["runId"].as_str()).collect::<Vec<_>>(),
        "rows": rows, "truncated": truncated,
    }))
}

fn dashboard(work: Working) -> Result<Value, String> {
    let ci = ci_db::dashboard_at(&work.path)?;
    // a history that cannot be read leaves the section empty and says why; the rest of the dashboard still builds
    let traces = match traces() {
        Ok(rows) => (rows, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    Ok(json!({
        "ok": true,
        "schemaVersion": 1,
        "runs": ci.runs,
        "jobs": ci.jobs,
        "cacheLayers": ci.cache_layers,
        "cacheTelemetry": dashboard_cache_telemetry(&work.path)?,
        "nxMisses": ci.nx_misses,
        "slowSteps": ci.slow_steps,
        "commands": ci.commands,
        "nxTasks": ci.nx_tasks,
        "tests": ci.tests,
        "frames": dashboard_frames(&work.path)?,
        "traces": traces.0,
        "tracesError": traces.1,
        "react": dashboard_react(&work.path)?,
        "suggestions": ci.suggestions,
    }))
}

/// The long steps known to have no breakdown: a JSON array of `job / step` keys.
fn read_baseline(path: &str) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read the baseline {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("the baseline {path} is not a JSON array of step keys: {e}"))
}

/// The static document the Pages job publishes next to `perf/report.json`: `ok` first, then the report; the file is replaced atomically.
fn report(work: &Working, out: Option<&str>) -> Result<Value, String> {
    let generated_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let document = ci_db::report_at(&work.path, generated_at, "postgres")?;
    let mut value = json!({ "ok": true });
    if let (Some(into), Value::Object(fields)) = (value.as_object_mut(), serde_json::to_value(&document).map_err(|e| e.to_string())?) {
        into.extend(fields);
    }
    if let Some(out) = out {
        let path = std::path::Path::new(out);
        let io = |p: &std::path::Path, e: std::io::Error| format!("cannot write {}: {e}", p.display());
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, value.to_string()).map_err(|e| io(&tmp, e))?;
        std::fs::rename(&tmp, path).map_err(|e| io(path, e))?;
    }
    Ok(value)
}

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    let mut rest = rest.to_vec();
    let db_file = match take(&mut rest, "--db-file") {
        Ok(v) => v,
        Err(e) => return Some(fail(e, "wf ci db --help")),
    };
    Some(match verb.as_str() {
        "merge" => {
            if rest.is_empty() {
                return Some(fail("merge wants the jobs' database files", "wf ci db merge <rows.sqlite>..."));
            }
            let merge = || working(&db_file).and_then(|work| {
                let conn = work.connect()?;
                let before = row_counts(&conn)?;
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
                // a run whose jobs kept no Nx task row (nothing ran) is still the run being reported: an empty list would send the whole window
                runs.extend(std::env::var("GITHUB_RUN_ID").ok().filter(|r| !r.is_empty()));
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
                let after = row_counts(&conn)?;
                drop(conn);
                let published = save(&work, &db_file, &merge_message(merged, &runs, &before, &after), &runs)?;
                Ok(json!({ "ok": true, "merged": merged, "skipped": skipped, "classified": classified, "unclassified": unclassified, "published": published }))
            });
            match merge() {
                Ok(out) => {
                    println!("{out}");
                    0
                }
                Err(e) => fail(e, "check the Postgres secret (SUPABASE_DB_URL) and psql"),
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
            match working(&db_file).and_then(dashboard) {
                Ok(snapshot) => {
                    println!("{snapshot}");
                    0
                }
                Err(e) => fail(e, "check the Postgres secret (SUPABASE_DB_URL) and psql"),
            }
        }
        "report" => {
            let out = match take(&mut rest, "--out") {
                Ok(v) => v,
                Err(e) => return Some(fail(e, "wf ci db report --out <file>")),
            };
            let baseline = match take(&mut rest, "--baseline").and_then(|b| b.map(|path| read_baseline(&path)).transpose()) {
                Ok(v) => v,
                Err(e) => return Some(fail(e, "wf ci db report --out <file> --baseline clis/pipeline/data/ci-uncovered-steps.json")),
            };
            if !rest.is_empty() {
                return Some(fail("report takes no argument but --out, --baseline and --db-file", "wf ci db report --out <file>"));
            }
            match working(&db_file).and_then(|work| report(&work, out.as_deref())) {
                Ok(document) => {
                    let uncovered: Vec<String> = document["uncovered"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect();
                    let new: Vec<&String> = baseline.as_ref().map(|known| uncovered.iter().filter(|k| !known.contains(*k)).collect()).unwrap_or_default();
                    let stale: Vec<&String> = baseline.iter().flatten().filter(|k| !uncovered.contains(*k)).collect();
                    if !new.is_empty() {
                        println!("{}", json!({ "ok": false, "out": out, "error": format!("{} long step(s) have no breakdown and are not in the baseline", new.len()), "newUncovered": new, "next": "record units for the step (CI_UNIT, joined by WF_CI_JOB_NAME and the step's time window), or add its key to the baseline with a reason in the commit" }));
                        return Some(1);
                    }
                    let tests: serde_json::Map<String, Value> = document["tests"]["kinds"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|k| (k["kind"].as_str().unwrap_or_default().to_string(), json!({ "runs": k["runs"].as_array().map_or(0, Vec::len), "tests": k["tests"].as_array().map_or(0, Vec::len), "failing": k["failing"].as_array().map_or(0, Vec::len), "flaky": k["flaky"].as_array().map_or(0, Vec::len) })))
                        .collect();
                    println!("{}", if out.is_some() { json!({ "ok": true, "out": out, "runs": document["runs"].as_array().map_or(0, Vec::len), "tests": tests, "uncovered": uncovered, "newUncovered": new, "staleBaseline": stale }) } else { document });
                    0
                }
                Err(e) => fail(e, "check the Postgres secret (SUPABASE_DB_URL) and psql"),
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
            match working(&db_file).and_then(|work| crate::infrastructure::ci_dashboard_suggest::record(work, &rest[0])) {
                Ok(result) => {
                    println!("{result}");
                    0
                }
                Err(e) => fail(e, "check the OpenCode route and CI ledger"),
            }
        }
        "pg-load" => {
            let only: Vec<String> = match take(&mut rest, "--tables") {
                Ok(t) => t.map(|t| t.split(',').map(str::to_string).collect()).unwrap_or_default(),
                Err(e) => return Some(fail(e, "wf ci db --help")),
            };
            let (to, days) = match (take(&mut rest, "--to"), take(&mut rest, "--days")) {
                (Ok(Some(to)), Ok(days)) => (to, days.map_or(Ok(1), |d| d.parse::<i64>().map_err(|e| e.to_string()))),
                (Err(e), _) | (_, Err(e)) => return Some(fail(e, "wf ci db --help")),
                _ => return Some(fail("pg-load wants --to <SECRET>", "wf ci db pg-load --to SUPABASE_DB_URL")),
            };
            match days.and_then(|days| working(&db_file).and_then(|work| wf_bucket::ci_pg::load(&work, &to, days, &only, &[]))) {
                Ok(done) => {
                    println!("{done}");
                    0
                }
                Err(e) => fail(e, "check the secret and psql"),
            }
        }
        "query" => {
            let Some(statement) = rest.first() else { return Some(fail("query wants one SQL statement", "wf ci db query 'SELECT COUNT(*) FROM CI_JOB'")) };
            match working(&db_file).and_then(|work| ci_db::query_file(&work.path, statement)) {
                Ok(rows) => {
                    println!("{}", json!({ "ok": true, "rows": rows }));
                    0
                }
                Err(e) => fail(e, "check the statement and the Postgres secret"),
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_replayed_and_distinct_cache_sessions_when_exported_then_only_recent_pipeline_counters_are_summed_once() {
        // Given 26 compiled runs, another workflow, and counters from distinct sessions
        let work = Working::detached().unwrap();
        let conn = work.connect().unwrap();
        ci_db::ensure_ledger(&conn).unwrap();
        for run in 1..=26 {
            conn.execute_batch(&format!("INSERT INTO CI_RUN (RUN_ID, WORKFLOW) VALUES ('{run}', 'ci-compiled-graph');")).unwrap();
        }
        conn.execute_batch("INSERT INTO CI_RUN (RUN_ID, WORKFLOW) VALUES ('99', 'CI Observatory');
            INSERT INTO CI_METRIC VALUES
            ('26', 1700000000000, 'ci.cache.requests', 'sccache-compiler', 'hit', 8),
            ('26', 1700000000000, 'ci.cache.requests', 'sccache-compiler', 'miss', 2),
            ('26', 1700000001000, 'ci.cache.requests', 'sccache-compiler', 'hit', 3),
            ('26', 1700000001000, 'ci.cache.requests', 'sccache-compiler', 'miss', 1),
            ('26', 1700000001000, 'ci.cache.store_requests', 'r2:cache', 'sccache-failure', 1),
            ('26', 1700000001000, 'ci.nx.tasks', 'unit', 'hit', 900),
            ('99', 1700000001000, 'ci.cache.requests', 'sccache-compiler', 'hit', 900),
            ('1', 1700000001000, 'ci.cache.requests', 'sccache-compiler', 'hit', 900);
            INSERT OR IGNORE INTO CI_METRIC VALUES ('26', 1700000000000, 'ci.cache.requests', 'sccache-compiler', 'hit', 999);").unwrap();
        // When the dashboard exports cache evidence from the ledger's primary-key deduplicated readings
        let evidence = dashboard_cache_telemetry(&work.path).unwrap();
        // Then old and unrelated runs and non-cache metrics cannot inflate the compiler totals
        assert_eq!(evidence["runIds"].as_array().unwrap().len(), 25);
        assert!(!evidence["runIds"].as_array().unwrap().contains(&json!("1")));
        assert_eq!(evidence["rows"].as_array().unwrap().len(), 3);
        let hits = evidence["rows"].as_array().unwrap().iter().find(|r| r["name"] == "hit").unwrap();
        assert_eq!((hits["total"].as_f64(), hits["samples"].as_i64()), (Some(11.0), Some(2)));
        assert_eq!((hits["firstAtMs"].as_i64(), hits["lastAtMs"].as_i64()), (Some(1_700_000_000_000), Some(1_700_000_001_000)));
        assert_eq!(evidence["truncated"], false);
    }

    #[test]
    fn given_private_ledger_values_when_dashboard_is_exported_then_only_public_measurements_are_present() {
        let work = Working::detached().unwrap();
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
        let reopened = work;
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
        let work = Working::detached().unwrap();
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
        let reopened = work;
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
