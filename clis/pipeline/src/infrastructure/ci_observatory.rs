//! `wf ci observatory [--out <file>] [--from <SECRET>]`: the one JSON snapshot the CI Observatory shows per lane, read from the Postgres copy of the CI
//! database (`wf_bucket::ci_pg`) and never written to it. One narrow SELECT per table over the newest runs (the server cuts a statement at 2 minutes).
use crate::infrastructure::test_plan::SHARD_TARGET_S;
use serde_json::{json, Map, Value};

/// A label is a lane name; a label from before lanes (`flow-tests`, `macos`) names none (only a read with no graph maps those, `ci_lanes::of_label`).
fn of_label(label: &str, _unit: &str) -> Option<String> {
    (!(label.ends_with("-tests") || label == "macos")).then(|| label.to_string())
}
use std::collections::BTreeMap;

pub const SCHEMA: &str = "ci-lanes/1";
/// The time a lane's slowest shard job should stay under.
pub const TARGET_S: i64 = 300;
const EXTENDED_CEILING_S: i64 = 600;
const RUNS: usize = 12;
/// A unit whose weight moved less than this many seconds, or less than half, does not disagree with its last run.
const DISAGREE_S: f64 = 20.0;

type Reader<'a> = &'a dyn Fn(&str) -> Result<Vec<Value>, String>;

fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default()
}

fn int(row: &Value, key: &str) -> i64 {
    row[key].as_i64().or_else(|| row[key].as_f64().map(|f| f as i64)).or_else(|| row[key].as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

fn quoted(runs: &[String]) -> String {
    runs.iter().map(|r| format!("'{}'", r.replace('\'', "''"))).collect::<Vec<_>>().join(", ")
}

/// The lane a job belongs to and its shard count: `rust-flow 3/5` or `rust-flow (3/5)` is a shard of a lane; a job with no shard suffix is no lane.
fn lane_of_job(job: &str) -> Option<(String, i64)> {
    let job = job.split_once(" / ").map_or(job, |(caller, _)| caller);
    let tail = |s: &str| s.split_once('/').and_then(|(n, of)| Some((n.trim().parse::<i64>().ok()?, of.trim().parse::<i64>().ok()?)));
    if let Some((head, inner)) = job.strip_suffix(')').and_then(|j| j.rsplit_once(" (")) {
        return tail(inner).and_then(|(_, of)| of_label(head, "").map(|lane| (lane, of)));
    }
    if let Some((head, last)) = job.rsplit_once(' ') {
        if let Some((_, of)) = tail(last) {
            return of_label(head, "").map(|lane| (lane, of));
        }
    }
    None
}

fn lane_budget(lane: &str) -> (i64, i64) {
    match lane {
        "android" => (EXTENDED_CEILING_S, EXTENDED_CEILING_S),
        "browser" | "rust-flow" | "integration" | "cli-e2e" => (TARGET_S, EXTENDED_CEILING_S),
        _ => (TARGET_S, TARGET_S),
    }
}

/// A step that is not the lane's own work: runner start and stop, checkout, the setup and install actions.
fn is_setup(step: &str) -> bool {
    step == "Set up job" || step == "Complete job" || step.starts_with("Post ") || step.starts_with("Run actions/") || step.starts_with("Run ./.github/actions/")
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    match values.len() {
        0 => 0.0,
        n if n % 2 == 1 => values[n / 2],
        n => (values[n / 2 - 1] + values[n / 2]) / 2.0,
    }
}

fn rate(hit: i64, total: i64) -> Value {
    if total == 0 { Value::Null } else { json!((hit as f64 / total as f64 * 1000.0).round() / 1000.0) }
}

struct Shard {
    job: String,
    secs: i64,
}

/// The snapshot over whatever `read` answers; `read` takes one SELECT and returns its rows as JSON objects.
pub fn snapshot(read: Reader, generated_at: i64) -> Result<Value, String> {
    let runs: Vec<(String, i64)> = read(&format!("SELECT run_id, MAX(ts) AS ts FROM jobs WHERE ts >= (SELECT MAX(ts) - 14 * 86400 FROM jobs) GROUP BY run_id ORDER BY MAX(ts) DESC LIMIT {RUNS}"))?
        .iter()
        .map(|r| (text(r, "run_id").to_string(), int(r, "ts")))
        .collect();
    let Some((newest, newest_at)) = runs.first().cloned() else { return Err("the Postgres copy holds no job in the last 14 days".into()) };
    let run_ids: Vec<String> = runs.iter().map(|(id, _)| id.clone()).collect();
    let jobs = read(&format!("SELECT run_id, job, secs FROM jobs WHERE run_id IN ({}) AND conclusion IS DISTINCT FROM 'skipped'", quoted(&run_ids)))?;

    // per lane, the newest run that ran it: its shard jobs
    let mut shards: BTreeMap<String, (String, i64, Vec<Shard>)> = BTreeMap::new();
    for run in &run_ids {
        let mut here: BTreeMap<String, (i64, Vec<Shard>)> = BTreeMap::new();
        for row in jobs.iter().filter(|r| text(r, "run_id") == run) {
            if let Some((lane, of)) = lane_of_job(text(row, "job")) {
                let entry = here.entry(lane).or_insert((of, Vec::new()));
                entry.0 = entry.0.max(of);
                entry.1.push(Shard { job: text(row, "job").to_string(), secs: int(row, "secs") });
            }
        }
        for (lane, (of, list)) in here {
            shards.entry(lane).or_insert((run.clone(), of, list));
        }
    }
    let lane_runs: Vec<String> = shards.values().map(|(run, _, _)| run.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let steps = if lane_runs.is_empty() { vec![] } else { read(&format!("SELECT run_id, job, step, duration_s FROM steps WHERE run_id IN ({})", quoted(&lane_runs)))? };
    let events = if lane_runs.is_empty() { vec![] } else { read(&format!("SELECT run_id, job, stage, layer, outcome FROM cache_events WHERE run_id IN ({}) AND phase = 'restore'", quoted(&lane_runs)))? };
    let tasks = if lane_runs.is_empty() { vec![] } else { read(&format!("SELECT run_id, job, outcome, COUNT(*) AS n FROM nx_tasks WHERE run_id IN ({}) GROUP BY run_id, job, outcome", quoted(&lane_runs)))? };
    let units = read("SELECT run_id, stage, unit, ms FROM (SELECT run_id, stage, unit, ms, DENSE_RANK() OVER (PARTITION BY stage ORDER BY run_id DESC) AS newest FROM shard_units WHERE outcome = 'ran') t WHERE newest <= 8")?;

    // unit seconds per lane and unit, newest run first
    let mut unit_runs: BTreeMap<String, BTreeMap<String, Vec<(i64, f64)>>> = BTreeMap::new();
    for row in &units {
        let unit = text(row, "unit");
        let Some(lane) = of_label(text(row, "stage"), unit) else { continue };
        let run: i64 = text(row, "run_id").parse().unwrap_or(0);
        unit_runs.entry(lane).or_default().entry(unit.to_string()).or_default().push((run, int(row, "ms") as f64 / 1000.0));
    }
    let unit_run_of = |lane: &str| units.iter().filter(|r| of_label(text(r, "stage"), text(r, "unit")).as_deref() == Some(lane)).map(|r| text(r, "run_id").to_string()).max_by_key(|r| r.parse::<i64>().unwrap_or(0));

    let lane_of_label = |row: &Value| of_label(text(row, "stage"), "").filter(|_| !text(row, "stage").is_empty()).or_else(|| lane_of_job(text(row, "job")).map(|(l, _)| l));
    let mut lanes: Vec<Value> = Vec::new();
    let names: std::collections::BTreeSet<&String> = shards.keys().chain(unit_runs.keys()).collect();
    for lane in names {
        let mut out = Map::new();
        out.insert("lane".into(), json!(lane));
        let (target, ceiling) = lane_budget(lane);
        out.insert("targetS".into(), json!(target));
        out.insert("ceilingS".into(), json!(ceiling));
        if let Some((run, of, list)) = shards.get(lane.as_str()) {
            let slowest = list.iter().max_by_key(|s| s.secs).expect("a lane's run has a job");
            let of_job = |job: &str| steps.iter().filter(|r| text(r, "run_id") == run && text(r, "job") == job).map(|r| (text(r, "step"), r["duration_s"].as_f64().unwrap_or(0.0))).fold((0.0, 0.0), |(setup, work), (name, s)| if is_setup(name) { (setup + s, work) } else { (setup, work + s) });
            let (setup, work) = of_job(&slowest.job);
            let split: Vec<(f64, f64)> = list.iter().map(|s| of_job(&s.job)).collect();
            let measured = split.iter().filter(|(a, b)| a + b > 0.0).count().max(1) as f64;
            let in_lane = |row: &&Value| text(row, "run_id") == run && lane_of_label(row).as_deref() == Some(lane.as_str());
            let sccache: Vec<&Value> = events.iter().filter(in_lane).filter(|r| text(r, "layer") == "sccache").collect();
            let tasks_of: Vec<&Value> = tasks.iter().filter(in_lane).collect();
            let nx_hit: i64 = tasks_of.iter().filter(|r| text(r, "outcome") == "hit").map(|r| int(r, "n")).sum();
            let nx_all: i64 = tasks_of.iter().map(|r| int(r, "n")).sum();
            out.insert("run".into(), json!(run));
            out.insert("shards".into(), json!(list.len().max(*of as usize)));
            out.insert("slowestJob".into(), json!(slowest.job));
            out.insert("slowestS".into(), json!(slowest.secs));
            out.insert("overTarget".into(), json!(slowest.secs > target));
            out.insert("overCeiling".into(), json!(slowest.secs > ceiling));
            out.insert("setupS".into(), json!(setup.round()));
            out.insert("workS".into(), json!(work.round()));
            out.insert("avgSetupS".into(), json!((split.iter().map(|s| s.0).sum::<f64>() / measured).round()));
            out.insert("avgWorkS".into(), json!((split.iter().map(|s| s.1).sum::<f64>() / measured).round()));
            out.insert("sccacheHitRate".into(), rate(sccache.iter().filter(|r| text(r, "outcome") == "ok").count() as i64, sccache.len() as i64));
            out.insert("nxHitRate".into(), rate(nx_hit, nx_all));
        }
        let mut oversized = Vec::new();
        let mut disagree = Vec::new();
        for (unit, runs) in unit_runs.get(lane).into_iter().flatten() {
            let mut newest_first = runs.clone();
            newest_first.sort_by_key(|r| std::cmp::Reverse(r.0));
            let weight = median(&mut newest_first.iter().map(|r| r.1).collect::<Vec<_>>());
            let last = newest_first[0].1;
            if weight > SHARD_TARGET_S as f64 {
                oversized.push(json!({ "unit": unit, "weightS": weight.round(), "limitS": SHARD_TARGET_S }));
            }
            if newest_first.len() >= 2 && (last - weight).abs() >= DISAGREE_S && (last > weight * 1.5 || last < weight / 1.5) {
                disagree.push(json!({ "unit": unit, "weightS": weight.round(), "lastS": last.round() }));
            }
        }
        let by_weight = |a: &Value, b: &Value| b["weightS"].as_f64().partial_cmp(&a["weightS"].as_f64()).unwrap_or(std::cmp::Ordering::Equal);
        oversized.sort_by(by_weight);
        disagree.sort_by(by_weight);
        out.insert("unitsRun".into(), json!(unit_run_of(lane)));
        out.insert("oversizedUnits".into(), json!(oversized));
        out.insert("disagreeingUnits".into(), json!(disagree));
        lanes.push(Value::Object(out));
    }
    lanes.sort_by_key(|l| std::cmp::Reverse(l["slowestS"].as_i64().unwrap_or(-1)));

    let all = |layer: &str| events.iter().filter(|r| text(r, "run_id") == newest && text(r, "layer") == layer).collect::<Vec<_>>();
    let sccache = all("sccache");
    let nx_newest: Vec<&Value> = tasks.iter().filter(|r| text(r, "run_id") == newest).collect();
    Ok(json!({
        "ok": true,
        "schema": SCHEMA,
        "generatedAt": generated_at,
        "source": "postgres",
        "targetS": TARGET_S,
        "unitLimitS": SHARD_TARGET_S,
        "window": { "runs": runs.len(), "newestRun": newest, "newestAt": newest_at },
        "cache": {
            "run": newest,
            "sccacheHitRate": rate(sccache.iter().filter(|r| text(r, "outcome") == "ok").count() as i64, sccache.len() as i64),
            "nxHitRate": rate(nx_newest.iter().filter(|r| text(r, "outcome") == "hit").map(|r| int(r, "n")).sum(), nx_newest.iter().map(|r| int(r, "n")).sum()),
        },
        "lanes": lanes,
    }))
}

fn fail(error: impl Into<String>, next: &str) -> i32 {
    println!("{}", json!({ "ok": false, "error": error.into(), "next": next }));
    1
}

pub fn run(args: &[String]) -> Option<i32> {
    let (mut out, mut from) = (None, "NEON_DATABASE_URL".to_string());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = it.next().cloned(),
            "--from" => from = it.next().cloned().unwrap_or(from),
            other => return Some(fail(format!("unknown argument {other}"), "wf ci observatory [--out <file>] [--from <SECRET>]")),
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let reader = |select: &str| {
        debug_assert!(select.trim_start().starts_with("SELECT"), "the observatory only reads");
        wf_bucket::ci_pg::rows(&from, select)
    };
    let snapshot = match snapshot(&reader, now) {
        Ok(s) => s,
        Err(e) => return Some(fail(e, "check the secret (`wf secret get NEON_DATABASE_URL`), psql and that `wf ci db merge` has loaded a run")),
    };
    match out {
        None => println!("{snapshot}"),
        Some(path) => {
            let path = std::path::Path::new(&path);
            let written = path.parent().filter(|p| !p.as_os_str().is_empty()).map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, snapshot.to_string()).and_then(|()| std::fs::rename(&tmp, path))
            });
            if let Err(e) = written {
                return Some(fail(format!("{}: {e}", path.display()), "--out <file>"));
            }
            println!("{}", json!({ "ok": true, "out": path.display().to_string(), "lanes": snapshot["lanes"].as_array().map_or(0, Vec::len), "newestRun": snapshot["window"]["newestRun"] }));
        }
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Postgres-shaped fake: each table answers the rows of a recent push (three rust-flow shards, one slow, and a browser shard of the older name).
    fn postgres(select: &str) -> Result<Vec<Value>, String> {
        let has = |t: &str| select.contains(t);
        let table = if has("FROM shard_units") { "units" } else if has("FROM steps") { "steps" } else if has("FROM cache_events") { "events" } else if has("FROM nx_tasks") { "tasks" } else if has("MAX(ts) AS ts") { "runs" } else { "jobs" };
        Ok(match table {
            "runs" => vec![json!({"run_id": "200", "ts": 2000}), json!({"run_id": "100", "ts": 1000})],
            "jobs" => vec![
                json!({"run_id": "200", "job": "rust-flow 1/3", "secs": 410}),
                json!({"run_id": "200", "job": "rust-flow 2/3", "secs": 250}),
                json!({"run_id": "200", "job": "rust-flow 3/3", "secs": 240}),
                json!({"run_id": "200", "job": "ci-gate", "secs": 4}),
                json!({"run_id": "200", "job": "android 1/1 / android-e2e-tests", "secs": 590}),
                json!({"run_id": "200", "job": "integration 1/1", "secs": 601}),
                json!({"run_id": "100", "job": "browser 1/2", "secs": 120}),
                json!({"run_id": "100", "job": "browser 2/2", "secs": 100}),
                json!({"run_id": "100", "job": "rust-flow 1/3", "secs": 999}),
            ],
            "steps" => vec![
                json!({"run_id": "200", "job": "rust-flow 1/3", "step": "Run ./.github/actions/setup-job", "duration_s": 90.0}),
                json!({"run_id": "200", "job": "rust-flow 1/3", "step": "rust-flow", "duration_s": 300.0}),
                json!({"run_id": "200", "job": "rust-flow 2/3", "step": "Set up job", "duration_s": 10.0}),
                json!({"run_id": "200", "job": "rust-flow 2/3", "step": "rust-flow", "duration_s": 230.0}),
            ],
            "events" => vec![
                json!({"run_id": "200", "job": "rust-flow 1/3", "stage": "rust-flow", "layer": "sccache", "outcome": "ok"}),
                json!({"run_id": "200", "job": "rust-flow 2/3", "stage": "rust-flow", "layer": "sccache", "outcome": "miss"}),
                json!({"run_id": "200", "job": "rust-flow 3/3", "stage": "rust-flow", "layer": "pnpm", "outcome": "ok"}),
            ],
            "tasks" => vec![json!({"run_id": "200", "job": "rust-flow 1/3", "outcome": "hit", "n": 3}), json!({"run_id": "200", "job": "rust-flow 1/3", "outcome": "ran", "n": 1})],
            "units" => vec![
                json!({"run_id": "200", "stage": "rust-flow", "unit": "crate-a", "ms": 600000}),
                json!({"run_id": "100", "stage": "rust-flow", "unit": "crate-a", "ms": 590000}),
                json!({"run_id": "200", "stage": "rust-flow", "unit": "crate-b", "ms": 200000}),
                json!({"run_id": "100", "stage": "rust-flow", "unit": "crate-b", "ms": 60000}),
                json!({"run_id": "200", "stage": "rust-flow", "unit": "crate-c", "ms": 10000}),
            ],
            _ => return Err(format!("the fake Postgres has no answer for {select}")),
        })
    }

    #[test]
    fn given_the_rows_of_two_runs_when_the_snapshot_is_made_then_each_lane_reads_its_newest_run() {
        // Given a Postgres copy whose newest run ran rust-flow and whose older run ran browser, and the older run's rust-flow shard
        // When the snapshot is made
        let snap = snapshot(&postgres, 5).unwrap();
        // Then rust-flow comes from the newest run (three shards, the slowest 410 s against the 300 s target) and browser from the older one
        let lane = |name: &str| snap["lanes"].as_array().unwrap().iter().find(|l| l["lane"] == name).cloned().unwrap();
        let flow = lane("rust-flow");
        assert_eq!((flow["run"].as_str(), flow["shards"].as_i64(), flow["slowestS"].as_i64(), flow["overTarget"].as_bool()), (Some("200"), Some(3), Some(410), Some(true)));
        assert_eq!(flow["slowestJob"], "rust-flow 1/3");
        let browser = lane("browser");
        assert_eq!((browser["run"].as_str(), browser["shards"].as_i64(), browser["overTarget"].as_bool()), (Some("100"), Some(2), Some(false)));
        assert_eq!((browser["targetS"].as_i64(), browser["ceilingS"].as_i64()), (Some(300), Some(600)));
        let android = lane("android");
        assert_eq!((android["targetS"].as_i64(), android["ceilingS"].as_i64(), android["overTarget"].as_bool()), (Some(600), Some(600), Some(false)));
        assert_eq!(flow["overCeiling"], false);
        assert_eq!(lane("integration")["overCeiling"], true);
        // And a job that belongs to no lane (the gate) is not one
        assert!(!snap["lanes"].as_array().unwrap().iter().any(|l| l["lane"] == "ci-gate"));
        assert_eq!((snap["schema"].as_str(), snap["window"]["newestRun"].as_str(), snap["targetS"].as_i64()), (Some("ci-lanes/1"), Some("200"), Some(300)));
    }

    #[test]
    fn given_step_rows_when_the_snapshot_is_made_then_setup_and_work_seconds_split_the_slowest_shard() {
        // Given the slowest shard's setup-job step of 90 s and its test step of 300 s, and a second shard of 10 s and 230 s
        let snap = snapshot(&postgres, 5).unwrap();
        let flow = snap["lanes"].as_array().unwrap().iter().find(|l| l["lane"] == "rust-flow").cloned().unwrap();
        // Then the slowest shard splits 90 / 300 and the lane averages over the shards that have steps
        assert_eq!((flow["setupS"].as_f64(), flow["workS"].as_f64()), (Some(90.0), Some(300.0)));
        assert_eq!((flow["avgSetupS"].as_f64(), flow["avgWorkS"].as_f64()), (Some(50.0), Some(265.0)));
    }

    #[test]
    fn given_cache_events_and_tasks_when_the_snapshot_is_made_then_the_hit_rates_are_per_lane() {
        let snap = snapshot(&postgres, 5).unwrap();
        let flow = snap["lanes"].as_array().unwrap().iter().find(|l| l["lane"] == "rust-flow").cloned().unwrap();
        // Then one of two sccache restores hit (the pnpm restore is not sccache) and three of four Nx tasks replayed
        assert_eq!((flow["sccacheHitRate"].as_f64(), flow["nxHitRate"].as_f64()), (Some(0.5), Some(0.75)));
        // And a lane with no cache rows has no rate, not zero
        let browser = snap["lanes"].as_array().unwrap().iter().find(|l| l["lane"] == "browser").cloned().unwrap();
        assert!(browser["sccacheHitRate"].is_null() && browser["nxHitRate"].is_null());
    }

    #[test]
    fn given_unit_spans_when_the_snapshot_is_made_then_oversized_and_disagreeing_units_are_listed() {
        let snap = snapshot(&postgres, 5).unwrap();
        let flow = snap["lanes"].as_array().unwrap().iter().find(|l| l["lane"] == "rust-flow").cloned().unwrap();
        // Then crate-a (median 595 s) is over the 150 s unit limit
        assert_eq!(flow["oversizedUnits"], json!([{"unit": "crate-a", "weightS": 595.0, "limitS": 150}]));
        // And crate-b weighs 130 s against its last 200 s, more than half off, so it disagrees; crate-a agrees with itself and crate-c has one run
        assert_eq!(flow["disagreeingUnits"], json!([{"unit": "crate-b", "weightS": 130.0, "lastS": 200.0}]));
        assert_eq!(flow["unitsRun"], "200");
    }

    #[test]
    fn given_a_database_without_jobs_when_the_snapshot_is_made_then_it_fails_instead_of_inventing_lanes() {
        let empty = |_: &str| -> Result<Vec<Value>, String> { Ok(vec![]) };
        assert!(snapshot(&empty, 5).unwrap_err().contains("no job"));
    }

    #[test]
    fn given_job_names_when_their_lane_is_read_then_shards_and_single_jobs_map_and_others_do_not() {
        assert_eq!(lane_of_job("node-flow 2/4"), Some(("node-flow".into(), 4)));
        assert_eq!(lane_of_job("browser 3/8"), Some(("browser".into(), 8)));
        assert_eq!(lane_of_job("android-e2e-tests"), None);
        assert_eq!(lane_of_job("ci-gate"), None);
    }
}
