//! `wf ci db merge|record|query|report|runs`: the CI database of `wf_bucket::ci_db`, which keeps what CI used to send to HEALTH_RPT. `merge` folds the
//! jobs' local files into a working copy of the shared sealed file on the state ref and puts it back (the report job), `record` adds one JSON row to the
//! job's local file, `query` runs one SQL statement on a working copy and `runs` writes the dashboard's run pages from one. `--db-file <path>` uses a
//! plain SQLite file instead of the shared one (tests).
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

/// The rows a read-only statement returns from a working copy of the shared database.
pub(crate) fn rows(statement: &str) -> Result<Vec<Value>, String> {
    working(&None).and_then(|work| ci_db::query_file(&work.path, statement))
}

/// The commit message of a merge: what it merged, then each table's row change and the runs it covers.
fn merge_message(merged: usize, runs: &[String], before: &std::collections::BTreeMap<String, u64>, after: &std::collections::BTreeMap<String, u64>) -> String {
    let changes: Vec<String> = after.iter().filter_map(|(table, n)| {
        let was = before.get(table).copied().unwrap_or(0);
        (*n != was).then(|| format!("{table}: {was} -> {n} ({:+})", *n as i64 - was as i64))
    }).collect();
    let mut message = format!("ci db: {merged} rows from {} run(s)\n\n", runs.len());
    message.push_str(&format!("runs: {}\n", if runs.is_empty() { "none".to_string() } else { runs.join(", ") }));
    message.push_str(&if changes.is_empty() { "tables: no row changed\n".to_string() } else { format!("tables:\n  {}\n", changes.join("\n  ")) });
    message
}

/// Puts the merged working copy on the state ref; with `--db-file` it is written to that file instead (the test seam, never a CI path).
fn save(work: &Working, db_file: &Option<String>, message: &str) -> Result<Value, String> {
    if let Some(path) = db_file {
        wf_bucket::ci_store::compact(&work.path)?;
        return std::fs::copy(&work.path, path).map(|_| Value::Null).map_err(|e| format!("{path}: {e}"));
    }
    wf_bucket::ci_store::push(work, message)
}

/// The long steps known to have no breakdown: a JSON array of `job / step` keys.
fn read_baseline(path: &str) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read the baseline {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("the baseline {path} is not a JSON array of step keys: {e}"))
}

/// The static document the Pages job publishes next to `perf/report.json`: `ok` first, then the report; the file is replaced atomically.
fn report(work: &Working, out: Option<&str>) -> Result<Value, String> {
    let generated_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let document = ci_db::report_at(&work.path, generated_at, "state-ref")?;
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
                let before = ci_db::row_counts(&work.path)?;
                let mut merged = 0;
                let mut skipped = Vec::new();
                for file in rest.iter().filter(|f| std::path::Path::new(f).is_file()) {
                    match ci_db::merge(&work.path, std::path::Path::new(file)) {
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
                let after = ci_db::row_counts(&work.path)?;
                let published = save(&work, &db_file, &merge_message(merged, &runs, &before, &after))?;
                Ok(json!({ "ok": true, "merged": merged, "skipped": skipped, "classified": classified, "unclassified": unclassified, "published": published }))
            });
            match merge() {
                Ok(out) => {
                    println!("{out}");
                    0
                }
                Err(e) => fail(e, "check CI_DB_KEY and that this checkout can fetch and push refs/wf/state"),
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
                Err(e) => fail(e, "check CI_DB_KEY and that this checkout can fetch and push refs/wf/state"),
            }
        }
        "runs" => {
            let (out, runs) = match (take(&mut rest, "--out"), take(&mut rest, "--runs")) {
                (Ok(Some(out)), Ok(runs)) => (out, runs),
                (Err(e), _) | (_, Err(e)) => return Some(fail(e, "wf ci db runs --out <dir> [--runs N]")),
                (Ok(None), _) => return Some(fail("runs wants --out <dir>", "wf ci db runs --out <dir> [--runs N]")),
            };
            let runs = match runs.map(|n| n.parse::<usize>()).transpose() {
                Ok(n) if n != Some(0) && rest.is_empty() => n.unwrap_or(crate::infrastructure::ci_run_pages::DEFAULT_RUNS),
                _ => return Some(fail("runs takes --out <dir>, --runs <N> of at least 1 and --db-file", "wf ci db runs --out <dir> [--runs N]")),
            };
            match working(&db_file).and_then(|work| crate::infrastructure::ci_run_pages::export(&work.path, std::path::Path::new(&out), runs)) {
                Ok(written) => {
                    println!("{written}");
                    0
                }
                Err(e) => fail(e, "check CI_DB_KEY and that this checkout can fetch refs/wf/state"),
            }
        }
        "query" => {
            let Some(statement) = rest.first() else { return Some(fail("query wants one SQL statement", "wf ci db query 'SELECT COUNT(*) FROM jobs'")) };
            match working(&db_file).and_then(|work| ci_db::query_file(&work.path, statement)) {
                Ok(rows) => {
                    println!("{}", json!({ "ok": true, "rows": rows }));
                    0
                }
                Err(e) => fail(e, "check the statement"),
            }
        }
        _ => return None,
    })
}
