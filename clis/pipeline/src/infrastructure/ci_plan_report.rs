//! `wf ci plan report`: the plan of a run against what its jobs did. A job that takes longer than expected means wrong prices; a target whose input
//! hash in the job is not the one in the plan never finds its saved pass, so it would run on every push.
use super::ci_jobs::Plan;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wf_bucket::ci_db::{self, LedgerTask, UnitSpan, Working};
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};

const SPEC: Spec = Spec { values: &["plan", "run", "db-file"], flags: &["send"], positional: Positional::None, ..Spec::NONE };

/// What one job was expected to take after its setup, and what it took from its first target's start to its last target's end.
#[derive(Debug, PartialEq)]
pub(crate) struct JobTime {
    pub job: String,
    pub expected_s: u64,
    pub actual_s: Option<u64>,
}

/// The plan in `path`, refused when it belongs to another run.
pub(crate) fn of_run(path: &str, run: &str) -> Result<Plan, String> {
    let plan = Plan::read(Path::new(path))?;
    match &plan.run {
        Some(planned) if planned != run => Err(format!("{path} is the plan of run {planned}, not of {run}")),
        _ => Ok(plan),
    }
}

pub(crate) fn times(plan: &Plan, spans: &[UnitSpan]) -> Vec<JobTime> {
    let mut seen: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for (span, end) in spans.iter().filter_map(|span| Some((span, span.ended_ms?))) {
        let whole = seen.entry(&span.job).or_insert((span.started_ms, end));
        *whole = (whole.0.min(span.started_ms), whole.1.max(end));
    }
    let actual_s = |job: &str| seen.get(job).and_then(|(start, end)| u64::try_from(end - start).ok()).map(|ms| ms.div_ceil(1000));
    plan.jobs.iter().map(|job| JobTime { job: job.name.clone(), expected_s: job.seconds, actual_s: actual_s(&job.name) }).collect()
}

pub(crate) fn table(jobs: &[JobTime]) -> String {
    let rows: String = jobs
        .iter()
        .map(|job| {
            let (actual, off) = job.actual_s.map_or_else(|| ("—".to_string(), "—".to_string()), |s| (format!("{s} s"), format!("{:+} s", s as i64 - job.expected_s as i64)));
            format!("| {} | {} s | {actual} | {off} |\n", job.job, job.expected_s)
        })
        .collect();
    format!("| Job | Expected | Actual | Off by |\n|---|---|---|---|\n{rows}")
}

fn hashed_differently(plan: &Plan, ran: &[LedgerTask]) -> Vec<String> {
    let planned: BTreeMap<&str, &str> = plan.targets.iter().map(|target| (target.id.as_str(), target.hash.as_str())).collect();
    let differing: BTreeSet<&str> = ran.iter().filter(|task| planned.get(task.task.as_str()).is_some_and(|hash| *hash != task.hash)).map(|task| task.task.as_str()).collect();
    differing.into_iter().map(str::to_string).collect()
}

fn send(jobs: &[JobTime]) {
    let mut gauges = wf_bucket::ci_metrics::Gauges::new();
    for job in jobs {
        let (group, shard) = job.job.split_once(' ').unwrap_or((&job.job, "1/1"));
        gauges.set("ci.shard.predicted_s", group, shard, job.expected_s as f64);
        if let Some(actual) = job.actual_s {
            gauges.set("ci.shard.actual_s", group, shard, actual as f64);
        }
    }
    gauges.send();
}

fn answer(p: &Parsed) -> Result<Value, String> {
    let path = p.val("plan").ok_or("--plan is required")?;
    let run = p.val("run").map(str::to_string).or_else(|| std::env::var("GITHUB_RUN_ID").ok().filter(|run| !run.is_empty()));
    let run = run.or_else(|| Plan::read(Path::new(path)).ok()?.run).ok_or("the plan names no run: pass --run <id>")?;
    let plan = of_run(path, &run)?;
    let work = p.val("db-file").map_or_else(Working::fetch, Working::open_file)?;
    let jobs = times(&plan, &ci_db::units_of(&work.path, Some(&run))?);
    let differing = hashed_differently(&plan, &ci_db::tasks_in(&work.path, Some(&run), None)?);
    for target in &differing {
        eprintln!("::warning title=hash differs from the plan::{target} read something in its job that the plan did not see, so its pass is never found");
    }
    if p.flag("send") {
        send(&jobs);
    }
    let rows: Vec<Value> = jobs.iter().map(|job| json!({ "job": job.job, "expectedSeconds": job.expected_s, "actualSeconds": job.actual_s })).collect();
    Ok(json!({ "schema": "ci-plan/1", "ok": true, "plan": "report", "run": run, "jobs": rows, "hashedDifferently": differing, "table": table(&jobs) }))
}

pub(crate) fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let answer = answer(&p).unwrap_or_else(|error| json!({ "schema": "ci-plan/1", "ok": false, "error": error, "next": "wf ci plan report --plan plan.json [--run <id>]" }));
    println!("{answer}");
    Some(i32::from(answer["ok"] != true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::from_value;

    fn plan() -> Plan {
        from_value(json!({
            "sha": "abc", "run": "7", "saved": [], "elsewhere": [],
            "jobs": [
                {"name": "tests 1/2", "group": "tests", "tools": [], "targets": ["a:unit", "b:unit"], "seconds": 10},
                {"name": "tests 2/2", "group": "tests", "tools": [], "targets": ["c:unit"], "seconds": 20},
            ],
            "targets": [{"id": "a:unit", "suite": "unit", "hash": "1", "why": "", "seconds": 5, "measured": true, "fresh": false}],
        }))
        .unwrap()
    }

    #[test]
    fn given_two_targets_side_by_side_when_a_job_is_timed_then_it_took_from_the_first_start_to_the_last_end() {
        // Given a job whose two targets overlap, and a job that left no row
        let span = |unit: &str, start: i64, end: Option<i64>| UnitSpan { run: "7".into(), job: "tests 1/2".into(), stage: "unit".into(), unit: unit.into(), started_ms: start, ended_ms: end, ms: None, outcome: "ran".into() };
        // When the plan is compared with the rows
        let times = times(&plan(), &[span("a:unit", 1_000, Some(9_000)), span("b:unit", 5_000, Some(13_000)), span("b:late", 6_000, None)]);
        // Then the first job took 12 s and nothing is said about the second
        assert_eq!(times.iter().map(|job| (job.job.as_str(), job.actual_s)).collect::<Vec<_>>(), [("tests 1/2", Some(12)), ("tests 2/2", None)]);
        assert!(table(&times).contains("| tests 1/2 | 10 s | 12 s | +2 s |"), "{}", table(&times));
    }

    #[test]
    fn given_a_target_that_hashed_differently_in_its_job_when_reported_then_it_is_named() {
        // Given a planned target with another hash in the job, and one the plan does not hold
        let task = |id: &str, hash: &str| LedgerTask { task: id.into(), hash: hash.into(), ..LedgerTask::default() };
        // When they are compared, then only the planned one is named, and equal hashes say nothing
        assert_eq!(hashed_differently(&plan(), &[task("a:unit", "2"), task("z:unit", "9")]), ["a:unit"]);
        assert!(hashed_differently(&plan(), &[task("a:unit", "1")]).is_empty());
    }
}
