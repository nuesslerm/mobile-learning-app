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
        SELECT RUN_ID, WALL_S, RUNNER_S, QUEUE_S_TOTAL, PEAK_JOBS,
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
        SELECT e.RUN_ID, SUM(e.OUTCOME = 'ok') AS hits, COUNT(*) AS attempts
        FROM recent JOIN CI_CACHE_EVENTS e USING (RUN_ID)
        WHERE e.PHASE = 'restore' AND e.OUTCOME IN ('ok', 'miss', 'timeout', 'error')
        GROUP BY e.RUN_ID
    ), dates AS (
        SELECT j.RUN_ID, MIN(j.STARTED) AS started
        FROM recent JOIN CI_JOBS j USING (RUN_ID)
        WHERE j.STARTED > 0 GROUP BY j.RUN_ID
    )
    SELECT RUN_ID AS runId, workflow, strftime('%Y-%m-%dT%H:%M:%fZ', started, 'unixepoch') AS recordedAt,
           WALL_S AS wallSeconds, RUNNER_S AS runnerSeconds,
           QUEUE_S_TOTAL AS queueSeconds, PEAK_JOBS AS peakJobs,
           hits AS cacheHits, attempts AS cacheAttempts
    FROM recent LEFT JOIN cache USING (RUN_ID) LEFT JOIN dates USING (RUN_ID)
    ORDER BY CAST(RUN_ID AS INTEGER) DESC";

const DASHBOARD_FRAMES: &str = "
    WITH points AS (
        SELECT strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) AS recordedAt,
               CASE WHEN CI_RUN <> '' AND CI_RUN NOT GLOB '*[^0-9]*' THEN CI_RUN END AS runId,
               CASE WHEN SOURCE = 'ci' THEN 'redroid' ELSE 'ios-simulator' END AS lane,
               VERSION AS journeyVersion, 'tamil-review' AS journey,
               METRIC AS metric, MEDIAN AS value, SAMPLE_COUNT AS sampleCount,
               ROW_NUMBER() OVER (PARTITION BY SOURCE, VERSION, METRIC ORDER BY RECORDED_AT DESC) AS point
        FROM APP_FRAME_METRICS
        WHERE JOURNEY = 'tamil-review' AND (
            (SOURCE = 'ci' AND PLATFORM = 'android'
              AND METRIC IN ('android.frames', 'android.jankyPct', 'android.frameP95Ms', 'android.frameP99Ms'))
            OR (SOURCE = 'local' AND PLATFORM = 'ios'
              AND SAMPLE_COUNT >= 3 AND METRIC IN ('ios.capturedFrames', 'ios.captureGapP95Ms'))
        )
    )
    SELECT recordedAt, runId, lane, journey, journeyVersion, metric, value, sampleCount
    FROM points WHERE point <= 90 AND recordedAt IS NOT NULL
    ORDER BY recordedAt DESC LIMIT 1200";

const DASHBOARD_REACT: &str = "
    SELECT RUN_ID AS runId, strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) AS recordedAt,
           SKIN AS skin, INTERACTION AS interaction, COMMITS AS commits
    FROM APP_REACT_METRICS
    WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
      AND strftime('%Y-%m-%dT%H:%M:%fZ', RECORDED_AT) IS NOT NULL
      AND SKIN IN ('tamagui', 'orca') AND INTERACTION IN ('open', 'reveal')
    ORDER BY RECORDED_AT DESC LIMIT 600";

fn record_react(path: &str) -> Result<Value, String> {
    let source = std::fs::read(path).map_err(|error| error.to_string())?;
    let report: Value = serde_json::from_slice(&source).map_err(|error| error.to_string())?;
    let run = std::env::var("GITHUB_RUN_ID").map_err(|_| "GITHUB_RUN_ID is required")?;
    if run.is_empty() || !run.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("GITHUB_RUN_ID must be numeric".into());
    }
    let skin = report["skin"].as_str().filter(|skin| matches!(*skin, "tamagui" | "orca")).ok_or("unsupported React skin")?;
    let interactions = report["interactions"].as_array().filter(|rows| rows.len() == 2).ok_or("two interactions are required")?;
    if report["schemaVersion"] != 1 || report["journey"] != "tamil-review" {
        return Err("unsupported React performance report".into());
    }
    let path = ci_db::local_path().ok_or("a job-local CI database is required")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut conn = ci_db::Connection::open(path).map_err(|error| error.to_string())?;
    ci_db::ensure_ledger(&conn)?;
    let tx = conn.transaction().map_err(|error| error.to_string())?;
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

fn dashboard(work: Working) -> Result<Value, String> {
    let conn = work.connect()?;
    ci_db::ensure_ledger(&conn)?;
    Ok(json!({
        "ok": true,
        "schemaVersion": 1,
        "runs": ci_db::query(&conn, DASHBOARD_RUNS)?,
        "frames": ci_db::query(&conn, DASHBOARD_FRAMES)?,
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
             INSERT INTO APP_FRAME_METRICS VALUES
               ('private-key','2026-12-03T00:00:00Z','private-sha',NULL,'local','ios','private-device','tamil-review',2,
                'ios.captureGapP95Ms','ms',3,35,34,36,'private-samples',NULL,'private-build'),
               ('private-control','2026-12-03T00:01:00Z','private-sha',NULL,'local','ios','private-device','tamil-review',2,
                'ios.captureGapP95Ms','ms',1,37,37,37,'private-samples',NULL,'private-build'),
               ('private-memory','2026-12-03T00:00:00Z','private-sha',NULL,'local','ios','private-device','tamil-review',2,
                'ios.loopGrowthBytes','bytes',3,1,1,1,'private-samples','private-memory','private-build');",
        ).unwrap();
        drop(conn);
        let reopened = Working::from_sealed([1; 32], Some(work.sealed().unwrap())).unwrap();
        let snapshot = dashboard(reopened).unwrap();
        assert_eq!(snapshot["frames"].as_array().unwrap().len(), 1);
        assert_eq!(snapshot["frames"][0]["value"], 35.0);
        assert_eq!(snapshot["react"][0]["commits"], 5);
        assert!(!snapshot.to_string().contains("private-"));
        assert!(!snapshot.to_string().contains("GrowthBytes"));
    }
}
