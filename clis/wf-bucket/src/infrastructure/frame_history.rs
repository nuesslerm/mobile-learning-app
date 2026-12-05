use super::ci_db::{self, Connection};
use rusqlite::params;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The one local database of every measurement: the span receiver of `wf --performance` and the frame history write the same file.
pub const DATABASE: &str = "clis/app-bench/history.sqlite";
/// Where the frame history lived before the two were merged; its rows are carried over into `DATABASE` once.
pub const LEGACY_DATABASE: &str = ".performance/history.sqlite";

/// The database a reader of the committed history opens (the dashboard): `WF_PERFORMANCE_DB` when it names a file, else the one in the repository.
/// Unlike [`database_path`] it is the same file in a hosted job.
pub fn committed_database() -> PathBuf {
    std::env::var_os("WF_PERFORMANCE_DB").filter(|p| !p.is_empty() && p != "off").map(PathBuf::from)
        .unwrap_or_else(|| wf_kit::root::repo_root().join(DATABASE))
}

pub fn database_path() -> Option<PathBuf> {
    if std::env::var("WF_PERFORMANCE_DB").as_deref() == Ok("off") {
        return None;
    }
    if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        return ci_db::local_path();
    }
    if let Some(path) = std::env::var_os("WF_PERFORMANCE_DB").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let root = wf_kit::root::repo_root();
    let database = root.join(DATABASE);
    if let Err(error) = adopt_legacy(&database, &root.join(LEGACY_DATABASE)) {
        eprintln!("frame history: could not carry {LEGACY_DATABASE} over into {DATABASE}: {error}");
    }
    Some(database)
}

/// Copies the frame rows of the legacy database into `database`, then sets the legacy file aside (`.migrated`) so the copy happens once.
pub fn adopt_legacy(database: &Path, legacy: &Path) -> Result<usize, String> {
    if !legacy.exists() {
        return Ok(0);
    }
    let conn = ci_db::open_ledger(database)?;
    let copied = copy(&conn, legacy, false)?;
    drop(conn);
    std::fs::rename(legacy, legacy.with_extension("sqlite.migrated")).map_err(|e| e.to_string())?;
    Ok(copied)
}

pub fn ensure(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS APP_FRAME_METRICS (
           RUN_KEY TEXT NOT NULL, RECORDED_AT TEXT NOT NULL, SHA TEXT NOT NULL, CI_RUN TEXT, SOURCE TEXT NOT NULL,
           PLATFORM TEXT NOT NULL, PROFILE TEXT NOT NULL, JOURNEY TEXT NOT NULL, VERSION INTEGER NOT NULL,
           METRIC TEXT NOT NULL, UNIT TEXT NOT NULL, SAMPLE_COUNT INTEGER NOT NULL, MEDIAN REAL NOT NULL,
           MINIMUM REAL NOT NULL, MAXIMUM REAL NOT NULL, SAMPLES TEXT NOT NULL, MEMORY_SERIES TEXT, BUILD_ID TEXT,
           PRIMARY KEY (RUN_KEY, METRIC)
         );
         CREATE INDEX IF NOT EXISTS APP_FRAME_TREND ON APP_FRAME_METRICS
           (JOURNEY, VERSION, SOURCE, PROFILE, METRIC, RECORDED_AT);",
    ).map_err(|e| e.to_string())
}

pub fn import(conn: &Connection, report: &Value, ci_run: Option<&str>, profile: Option<&str>) -> Result<usize, String> {
    let field = |value: &Value, key: &str| value[key].as_str().filter(|s| !s.is_empty()).ok_or_else(|| format!("frame report is missing {key}")).map(str::to_owned);
    if report["ok"] == false {
        return Err("failed benchmark reports have no measurements".into());
    }
    let env = &report["env"];
    let sha = field(report, "commit")?;
    let timestamp = field(report, "recordedAt")?;
    let platform = field(env, "platform")?;
    let journey = field(env, "journey")?;
    let version = env["journeyVersion"].as_i64().filter(|&v| v > 0).ok_or("frame report is missing journeyVersion")?;
    let source = if ci_run.is_some() { "ci" } else { "local" };
    let device = field(env, "device")?;
    let profile = profile.or_else(|| env["profile"].as_str()).unwrap_or(&device);
    let build = env["url"].as_str().and_then(|url| url.split_once("/group/"))
        .and_then(|(_, path)| path.split(['/', '?', '#']).next())
        .filter(|id| id.len() == 36 && id.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-'));
    let key = format!("{source}/{}/{platform}/{profile}/{journey}/{timestamp}/{sha}", ci_run.unwrap_or(""));
    let metrics = report["metrics"].as_object().filter(|m| !m.is_empty()).ok_or("frame report has no metrics")?;
    ensure(conn)?;
    let transaction = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut inserted = 0;
    for (name, metric) in metrics {
        let unit = field(metric, "unit")?;
        let samples = metric["values"].as_array().filter(|v| !v.is_empty() && v.iter().all(Value::is_number))
            .ok_or_else(|| format!("{name} has no numeric samples"))?;
        let bound = |key| metric[key].as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("{name} is missing {key}"));
        let (median, min, max) = (bound("median")?, bound("min")?, bound("max")?);
        let memory = (name.ends_with(".loopGrowthBytes") && report["memorySamplesBytes"].is_array()).then(|| report["memorySamplesBytes"].to_string());
        inserted += transaction.execute(
            "INSERT OR IGNORE INTO APP_FRAME_METRICS VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
            params![key, timestamp, sha, ci_run, source, platform, profile, journey, version, name, unit, samples.len(), median, min, max, metric["values"].to_string(), memory, build],
        ).map_err(|e| e.to_string())?;
    }
    transaction.commit().map_err(|e| e.to_string())?;
    Ok(inserted)
}

pub fn copy(conn: &Connection, from: &Path, locals_only: bool) -> Result<usize, String> {
    ensure(conn)?;
    conn.execute("ATTACH DATABASE ?1 AS frame_source", [from.to_string_lossy()]).map_err(|e| e.to_string())?;
    let result = (|| {
        let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM frame_source.sqlite_master WHERE type = 'table' AND name = 'APP_FRAME_METRICS')", [], |row| row.get(0))?;
        if !exists {
            return Ok(0);
        }
        conn.execute(
            "INSERT OR IGNORE INTO APP_FRAME_METRICS SELECT * FROM frame_source.APP_FRAME_METRICS WHERE (?1 = 0 OR SOURCE = 'local')",
            [locals_only],
        )
    })();
    conn.execute("DETACH DATABASE frame_source", []).map_err(|e| e.to_string())?;
    result.map_err(|e: rusqlite::Error| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_local_and_hosted_reports_when_synced_twice_then_samples_remain_separate_and_unique() {
        let report = json!({
            "ok": true, "commit": "abcdef", "recordedAt": "2026-12-03T19:30:00Z",
            "env": { "platform": "android", "device": "sim", "journey": "tamil-review", "journeyVersion": 2 },
            "metrics": { "android.loopGrowthBytes": { "unit": "bytes", "median": -20, "min": -22, "max": -18, "values": [-22, -18] } },
            "memorySamplesBytes": [[50, 28], [50, 32]]
        });
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("rows.sqlite");
        let captured = ci_db::open_ledger(&path).unwrap();
        assert_eq!(import(&captured, &report, None, None).unwrap(), 1);
        assert_eq!(import(&captured, &report, Some("12"), Some("redroid")).unwrap(), 1);
        let merged = Connection::open_in_memory().unwrap();
        assert_eq!(copy(&merged, &path, true).unwrap(), 1);
        assert_eq!(copy(&merged, &path, false).unwrap(), 1);
        assert_eq!(copy(&merged, &path, false).unwrap(), 0);
        let rows = ci_db::query(&merged, "SELECT SOURCE, MEDIAN, MEMORY_SERIES FROM APP_FRAME_METRICS ORDER BY SOURCE").unwrap();
        assert_eq!(rows, [
            json!({"SOURCE":"ci","MEDIAN":-20.0,"MEMORY_SERIES":"[[50,28],[50,32]]"}),
            json!({"SOURCE":"local","MEDIAN":-20.0,"MEMORY_SERIES":"[[50,28],[50,32]]"}),
        ]);
    }
    #[test]
    fn given_a_legacy_frame_database_when_adopted_then_its_rows_move_once_into_the_one_database() {
        let report = json!({
            "ok": true, "commit": "abcdef", "recordedAt": "2026-12-03T19:30:00Z",
            "env": { "platform": "ios", "device": "sim", "journey": "tamil-review", "journeyVersion": 1 },
            "metrics": { "ios.hitches": { "unit": "ms", "median": 2.0, "min": 1.0, "max": 3.0, "values": [1.0, 3.0] } }
        });
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join("legacy.sqlite");
        let database = temp.path().join("history.sqlite");
        import(&ci_db::open_ledger(&legacy).unwrap(), &report, None, None).unwrap();
        assert_eq!(adopt_legacy(&database, &legacy).unwrap(), 1);
        assert!(!legacy.exists() && legacy.with_extension("sqlite.migrated").exists());
        assert_eq!(adopt_legacy(&database, &legacy).unwrap(), 0);
        let rows = ci_db::query(&ci_db::open_ledger(&database).unwrap(), "SELECT METRIC FROM APP_FRAME_METRICS").unwrap();
        assert_eq!(rows, [json!({"METRIC":"ios.hitches"})]);
    }
}
