//! `wf ci observatory [--out <file>] [--from <state|file>]`: the one JSON snapshot the CI Observatory shows per group of jobs, read from the shared CI
//! database (`wf_bucket::ci_store`) and never written to it. One narrow SELECT per table over the newest runs.
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use wf_bucket::job_name;

pub const SCHEMA: &str = "ci-job-groups/1";
/// The time a group's slowest shard job should stay under.
pub const TARGET_S: i64 = 300;
const EXTENDED_CEILING_S: i64 = 600;
/// A target that takes longer than this leaves its job little room for another.
const UNIT_LIMIT_S: u64 = 150;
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

/// The group a job belongs to and how many jobs it has: `tests 3/5` is one of five; a job with no place in a group (`ci-gate`) has none.
fn group_of_job(job: &str) -> Option<(String, i64)> {
    let (group, place) = job_name::split(job);
    let (_, of) = place?.split_once('/')?;
    Some((group.to_string(), of.trim().parse().ok()?))
}

/// The seconds the slowest job of a group should stay under, and the most it may take. A browser, device or whole-binary test cannot be cut in two.
pub(crate) fn group_budget(group: &str) -> (i64, i64) {
    if group == "android" { (EXTENDED_CEILING_S, EXTENDED_CEILING_S) } else { (TARGET_S, EXTENDED_CEILING_S) }
}

/// A step that is not the group's own work: runner start and stop, checkout, the setup and install actions.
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
    let Some((newest, newest_at)) = runs.first().cloned() else { return Err("the shared CI database holds no job in the last 14 days".into()) };
    let run_ids: Vec<String> = runs.iter().map(|(id, _)| id.clone()).collect();
    let jobs = read(&format!("SELECT run_id, job, secs FROM jobs WHERE run_id IN ({}) AND conclusion IS DISTINCT FROM 'skipped'", quoted(&run_ids)))?;

    // per group, the newest run that ran it: its shard jobs
    let mut shards: BTreeMap<String, (String, i64, Vec<Shard>)> = BTreeMap::new();
    for run in &run_ids {
        let mut here: BTreeMap<String, (i64, Vec<Shard>)> = BTreeMap::new();
        for row in jobs.iter().filter(|r| text(r, "run_id") == run) {
            if let Some((group, of)) = group_of_job(text(row, "job")) {
                let entry = here.entry(group).or_insert((of, Vec::new()));
                entry.0 = entry.0.max(of);
                entry.1.push(Shard { job: text(row, "job").to_string(), secs: int(row, "secs") });
            }
        }
        for (group, (of, list)) in here {
            shards.entry(group).or_insert((run.clone(), of, list));
        }
    }
    let group_runs: Vec<String> = shards.values().map(|(run, _, _)| run.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let steps = if group_runs.is_empty() { vec![] } else { read(&format!("SELECT run_id, job, step, duration_s FROM steps WHERE run_id IN ({})", quoted(&group_runs)))? };
    let events = if group_runs.is_empty() { vec![] } else { read(&format!("SELECT run_id, job, stage, layer, outcome FROM cache_events WHERE run_id IN ({}) AND phase = 'restore'", quoted(&group_runs)))? };
    let tasks = if group_runs.is_empty() { vec![] } else { read(&format!("SELECT run_id, job, outcome, COUNT(*) AS n FROM nx_tasks WHERE run_id IN ({}) GROUP BY run_id, job, outcome", quoted(&group_runs)))? };
    let units = read(&format!("SELECT run_id, job, unit, ms FROM shard_units WHERE outcome = 'ran' AND run_id IN ({})", quoted(&run_ids)))?;
    let group_of = |row: &Value| group_of_job(text(row, "job")).map(|(group, _)| group);

    // unit seconds per group and unit, newest run first
    let mut unit_runs: BTreeMap<String, BTreeMap<String, Vec<(i64, f64)>>> = BTreeMap::new();
    for row in &units {
        let unit = text(row, "unit");
        let Some(group) = group_of(row) else { continue };
        let run: i64 = text(row, "run_id").parse().unwrap_or(0);
        unit_runs.entry(group).or_default().entry(unit.to_string()).or_default().push((run, int(row, "ms") as f64 / 1000.0));
    }
    let unit_run_of = |group: &str| units.iter().filter(|r| group_of(r).as_deref() == Some(group)).map(|r| text(r, "run_id").to_string()).max_by_key(|r| r.parse::<i64>().unwrap_or(0));

    let mut groups: Vec<Value> = Vec::new();
    let names: std::collections::BTreeSet<&String> = shards.keys().chain(unit_runs.keys()).collect();
    for group in names {
        let mut out = Map::new();
        out.insert("group".into(), json!(group));
        let (target, ceiling) = group_budget(group);
        out.insert("targetS".into(), json!(target));
        out.insert("ceilingS".into(), json!(ceiling));
        if let Some((run, of, list)) = shards.get(group.as_str()) {
            let slowest = list.iter().max_by_key(|s| s.secs).expect("a group's run has a job");
            let of_job = |job: &str| steps.iter().filter(|r| text(r, "run_id") == run && text(r, "job") == job).map(|r| (text(r, "step"), r["duration_s"].as_f64().unwrap_or(0.0))).fold((0.0, 0.0), |(setup, work), (name, s)| if is_setup(name) { (setup + s, work) } else { (setup, work + s) });
            let (setup, work) = of_job(&slowest.job);
            let split: Vec<(f64, f64)> = list.iter().map(|s| of_job(&s.job)).collect();
            let measured = split.iter().filter(|(a, b)| a + b > 0.0).count().max(1) as f64;
            let in_group = |row: &&Value| text(row, "run_id") == run && group_of(row).as_deref() == Some(group.as_str());
            let sccache: Vec<&Value> = events.iter().filter(in_group).filter(|r| text(r, "layer") == "sccache").collect();
            let tasks_of: Vec<&Value> = tasks.iter().filter(in_group).collect();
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
        for (unit, runs) in unit_runs.get(group).into_iter().flatten() {
            let mut newest_first = runs.clone();
            newest_first.sort_by_key(|r| std::cmp::Reverse(r.0));
            let weight = median(&mut newest_first.iter().map(|r| r.1).collect::<Vec<_>>());
            let last = newest_first[0].1;
            if weight > UNIT_LIMIT_S as f64 {
                oversized.push(json!({ "unit": unit, "weightS": weight.round(), "limitS": UNIT_LIMIT_S }));
            }
            if newest_first.len() >= 2 && (last - weight).abs() >= DISAGREE_S && (last > weight * 1.5 || last < weight / 1.5) {
                disagree.push(json!({ "unit": unit, "weightS": weight.round(), "lastS": last.round() }));
            }
        }
        let by_weight = |a: &Value, b: &Value| b["weightS"].as_f64().partial_cmp(&a["weightS"].as_f64()).unwrap_or(std::cmp::Ordering::Equal);
        oversized.sort_by(by_weight);
        disagree.sort_by(by_weight);
        out.insert("unitsRun".into(), json!(unit_run_of(group)));
        out.insert("oversizedUnits".into(), json!(oversized));
        out.insert("disagreeingUnits".into(), json!(disagree));
        groups.push(Value::Object(out));
    }
    groups.sort_by_key(|l| std::cmp::Reverse(l["slowestS"].as_i64().unwrap_or(-1)));

    let all = |layer: &str| events.iter().filter(|r| text(r, "run_id") == newest && text(r, "layer") == layer).collect::<Vec<_>>();
    let sccache = all("sccache");
    let nx_newest: Vec<&Value> = tasks.iter().filter(|r| text(r, "run_id") == newest).collect();
    Ok(json!({
        "ok": true,
        "schema": SCHEMA,
        "generatedAt": generated_at,
        "source": "state-ref",
        "targetS": TARGET_S,
        "unitLimitS": UNIT_LIMIT_S,
        "window": { "runs": runs.len(), "newestRun": newest, "newestAt": newest_at },
        "cache": {
            "run": newest,
            "sccacheHitRate": rate(sccache.iter().filter(|r| text(r, "outcome") == "ok").count() as i64, sccache.len() as i64),
            "nxHitRate": rate(nx_newest.iter().filter(|r| text(r, "outcome") == "hit").map(|r| int(r, "n")).sum(), nx_newest.iter().map(|r| int(r, "n")).sum()),
        },
        "groups": groups,
    }))
}

fn fail(error: impl Into<String>, next: &str) -> i32 {
    println!("{}", json!({ "ok": false, "error": error.into(), "next": next }));
    1
}

pub fn run(args: &[String]) -> Option<i32> {
    let (mut out, mut from) = (None, "state".to_string());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = it.next().cloned(),
            "--from" => from = it.next().cloned().unwrap_or(from),
            other => return Some(fail(format!("unknown argument {other}"), "wf ci observatory [--out <file>] [--from <state|file>]")),
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let work = match if from == "state" { wf_bucket::ci_db::Working::fetch() } else { wf_bucket::ci_db::Working::open_file(&from) } {
        Ok(work) => work,
        Err(e) => return Some(fail(e, "check CI_DB_KEY and that this checkout can fetch refs/wf/state")),
    };
    let reader = |select: &str| {
        debug_assert!(select.trim_start().starts_with("SELECT"), "the observatory only reads");
        wf_bucket::ci_store::rows_in(&work, select)
    };
    let snapshot = match snapshot(&reader, now) {
        Ok(s) => s,
        Err(e) => return Some(fail(e, "check that `wf ci db merge` has stored a run")),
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
            println!("{}", json!({ "ok": true, "out": path.display().to_string(), "groups": snapshot["groups"].as_array().map_or(0, Vec::len), "newestRun": snapshot["window"]["newestRun"] }));
        }
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake database: each table answers the rows of a recent push (three tests shards, one slow, and a browser shard of the older name).
    fn postgres(select: &str) -> Result<Vec<Value>, String> {
        let has = |t: &str| select.contains(t);
        let table = if has("FROM shard_units") { "units" } else if has("FROM steps") { "steps" } else if has("FROM cache_events") { "events" } else if has("FROM nx_tasks") { "tasks" } else if has("MAX(ts) AS ts") { "runs" } else { "jobs" };
        Ok(match table {
            "runs" => vec![json!({"run_id": "200", "ts": 2000}), json!({"run_id": "100", "ts": 1000})],
            "jobs" => vec![
                json!({"run_id": "200", "job": "tests 1/3", "secs": 410}),
                json!({"run_id": "200", "job": "tests 2/3", "secs": 250}),
                json!({"run_id": "200", "job": "tests 3/3", "secs": 240}),
                json!({"run_id": "200", "job": "ci-gate", "secs": 4}),
                json!({"run_id": "200", "job": "android 1/1 / android 1/1", "secs": 590}),
                json!({"run_id": "200", "job": "integration 1/1", "secs": 601}),
                json!({"run_id": "100", "job": "browser 1/2", "secs": 120}),
                json!({"run_id": "100", "job": "browser 2/2", "secs": 100}),
                json!({"run_id": "100", "job": "tests 1/3", "secs": 999}),
            ],
            "steps" => vec![
                json!({"run_id": "200", "job": "tests 1/3", "step": "Run ./.github/actions/setup-job", "duration_s": 90.0}),
                json!({"run_id": "200", "job": "tests 1/3", "step": "tests", "duration_s": 300.0}),
                json!({"run_id": "200", "job": "tests 2/3", "step": "Set up job", "duration_s": 10.0}),
                json!({"run_id": "200", "job": "tests 2/3", "step": "tests", "duration_s": 230.0}),
            ],
            "events" => vec![
                json!({"run_id": "200", "job": "tests 1/3", "stage": "tests", "layer": "sccache", "outcome": "ok"}),
                json!({"run_id": "200", "job": "tests 2/3", "stage": "tests", "layer": "sccache", "outcome": "miss"}),
                json!({"run_id": "200", "job": "tests 3/3", "stage": "tests", "layer": "pnpm", "outcome": "ok"}),
            ],
            "tasks" => vec![json!({"run_id": "200", "job": "tests 1/3", "outcome": "hit", "n": 3}), json!({"run_id": "200", "job": "tests 1/3", "outcome": "ran", "n": 1})],
            "units" => vec![
                json!({"run_id": "200", "job": "tests 1/3", "unit": "crate-a", "ms": 600000}),
                json!({"run_id": "100", "job": "tests 1/3", "unit": "crate-a", "ms": 590000}),
                json!({"run_id": "200", "job": "tests 1/3", "unit": "crate-b", "ms": 200000}),
                json!({"run_id": "100", "job": "tests 1/3", "unit": "crate-b", "ms": 60000}),
                json!({"run_id": "200", "job": "tests 1/3", "unit": "crate-c", "ms": 10000}),
            ],
            _ => return Err(format!("the fake has no answer for {select}")),
        })
    }

    #[test]
    fn given_the_rows_of_two_runs_when_the_snapshot_is_made_then_each_group_reads_its_newest_run() {
        // Given a database whose newest run ran tests and whose older run ran browser, and the older run's tests shard
        // When the snapshot is made
        let snap = snapshot(&postgres, 5).unwrap();
        // Then tests comes from the newest run (three shards, the slowest 410 s against the 300 s target) and browser from the older one
        let group = |name: &str| snap["groups"].as_array().unwrap().iter().find(|l| l["group"] == name).cloned().unwrap();
        let flow = group("tests");
        assert_eq!((flow["run"].as_str(), flow["shards"].as_i64(), flow["slowestS"].as_i64(), flow["overTarget"].as_bool()), (Some("200"), Some(3), Some(410), Some(true)));
        assert_eq!(flow["slowestJob"], "tests 1/3");
        let browser = group("browser");
        assert_eq!((browser["run"].as_str(), browser["shards"].as_i64(), browser["overTarget"].as_bool()), (Some("100"), Some(2), Some(false)));
        assert_eq!((browser["targetS"].as_i64(), browser["ceilingS"].as_i64()), (Some(300), Some(600)));
        let android = group("android");
        assert_eq!((android["targetS"].as_i64(), android["ceilingS"].as_i64(), android["overTarget"].as_bool()), (Some(600), Some(600), Some(false)));
        assert_eq!(flow["overCeiling"], false);
        assert_eq!(group("integration")["overCeiling"], true);
        // And a job that belongs to no group (the gate) is not one
        assert!(!snap["groups"].as_array().unwrap().iter().any(|l| l["group"] == "ci-gate"));
        assert_eq!((snap["schema"].as_str(), snap["window"]["newestRun"].as_str(), snap["targetS"].as_i64()), (Some("ci-job-groups/1"), Some("200"), Some(300)));
    }

    #[test]
    fn given_step_rows_when_the_snapshot_is_made_then_setup_and_work_seconds_split_the_slowest_shard() {
        // Given the slowest shard's setup-job step of 90 s and its test step of 300 s, and a second shard of 10 s and 230 s
        let snap = snapshot(&postgres, 5).unwrap();
        let flow = snap["groups"].as_array().unwrap().iter().find(|l| l["group"] == "tests").cloned().unwrap();
        // Then the slowest shard splits 90 / 300 and the group averages over the shards that have steps
        assert_eq!((flow["setupS"].as_f64(), flow["workS"].as_f64()), (Some(90.0), Some(300.0)));
        assert_eq!((flow["avgSetupS"].as_f64(), flow["avgWorkS"].as_f64()), (Some(50.0), Some(265.0)));
    }

    #[test]
    fn given_cache_events_and_tasks_when_the_snapshot_is_made_then_the_hit_rates_are_per_group() {
        let snap = snapshot(&postgres, 5).unwrap();
        let flow = snap["groups"].as_array().unwrap().iter().find(|l| l["group"] == "tests").cloned().unwrap();
        // Then one of two sccache restores hit (the pnpm restore is not sccache) and three of four Nx tasks replayed
        assert_eq!((flow["sccacheHitRate"].as_f64(), flow["nxHitRate"].as_f64()), (Some(0.5), Some(0.75)));
        // And a group with no cache rows has no rate, not zero
        let browser = snap["groups"].as_array().unwrap().iter().find(|l| l["group"] == "browser").cloned().unwrap();
        assert!(browser["sccacheHitRate"].is_null() && browser["nxHitRate"].is_null());
    }

    #[test]
    fn given_unit_spans_when_the_snapshot_is_made_then_oversized_and_disagreeing_units_are_listed() {
        let snap = snapshot(&postgres, 5).unwrap();
        let flow = snap["groups"].as_array().unwrap().iter().find(|l| l["group"] == "tests").cloned().unwrap();
        // Then crate-a (median 595 s) is over the 150 s unit limit
        assert_eq!(flow["oversizedUnits"], json!([{"unit": "crate-a", "weightS": 595.0, "limitS": 150}]));
        // And crate-b weighs 130 s against its last 200 s, more than half off, so it disagrees; crate-a agrees with itself and crate-c has one run
        assert_eq!(flow["disagreeingUnits"], json!([{"unit": "crate-b", "weightS": 130.0, "lastS": 200.0}]));
        assert_eq!(flow["unitsRun"], "200");
    }

    #[test]
    fn given_a_database_without_jobs_when_the_snapshot_is_made_then_it_fails_instead_of_inventing_groups() {
        let empty = |_: &str| -> Result<Vec<Value>, String> { Ok(vec![]) };
        assert!(snapshot(&empty, 5).unwrap_err().contains("no job"));
    }

    #[test]
    fn given_job_names_when_their_group_is_read_then_shards_and_single_jobs_map_and_others_do_not() {
        assert_eq!(group_of_job("ios 2/4"), Some(("ios".into(), 4)));
        assert_eq!(group_of_job("browser 3/8"), Some(("browser".into(), 8)));
        assert_eq!(group_of_job("android-e2e-tests"), None);
        assert_eq!(group_of_job("ci-gate"), None);
    }
}
