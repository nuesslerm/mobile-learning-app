//! `wf ci run`: runs the targets one job of the plan has (`wf ci plan jobs`) and writes what each did where the report reads it: the job's own
//! database, the job log and, for the browser and device tests, one summary of their recordings.
use super::ci_jobs::{Plan, Planned};
use super::ci_tests::{self, Capture, Captured};
use super::ci_units::{self, JobRows};
use super::e2e_tests::repo;
use super::target_ledger::{self, TaskRun};
use crate::domain::jobs::{self, Job};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};
use wf_run::{Engine, Reader, Request};

const SPEC: Spec = Spec { values: &["job", "plan", "out"], positional: Positional::None, ..Spec::NONE };
const NEXT: &str = "wf ci run --job \"<name>\" --plan plan.json (the names: wf ci plan jobs --plan-file plan.json)";
/// How many targets run beside each other: a runner has four cores.
const PARALLEL: usize = 4;

/// The browser or device test of a target `e2e-<test>:e2e-<platform>`.
fn harness_test(target: &str) -> Option<(&str, &str)> {
    let (package, name) = target.split_once(':')?;
    Some((package.strip_prefix("e2e-")?, name.strip_prefix("e2e-")?))
}

/// Whether the job's targets are browser or device tests, each a `wf test run` of its own.
fn on_harness(job: &Job) -> bool {
    jobs::GROUPS.iter().any(|group| group.name == job.group && group.after.is_some())
}

/// What the tests of one harness are given: where their recordings go and the state they share, so the app starts cold once.
fn harness_env(sha: &str, out: &Path) -> Result<Vec<(String, String)>, String> {
    let me = match std::env::var("WF_E2E_BIN") {
        Ok(bin) if !bin.is_empty() => bin,
        _ => std::env::current_exe().map_err(|why| format!("the path of this wf: {why}"))?.display().to_string(),
    };
    let at = |path: &Path| path.display().to_string();
    Ok(vec![("WF_E2E_BIN".into(), me), ("WF_E2E_SHA".into(), sha.to_string()), ("WF_E2E_OUT".into(), at(out)), ("WF_E2E_STATE".into(), at(&out.join("warm.json")))])
}

/// The summary a test left: this run's when it ran, else the one saved with the pass that was replayed.
fn summary_of(root: &Path, out: &Path, (test, platform): (&str, &str), ran: bool) -> Value {
    let file = if ran { out.join(test).join("summary.json") } else { root.join(".e2e-results").join(platform).join(format!("{test}.json")) };
    std::fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_else(|| json!({ "ok": false, "units": [], "note": format!("no summary at {}", file.display()) }))
}

/// One summary of every test of the job, which the workflow's summary step prints.
fn write_summary(root: &Path, out: &Path, sha: &str, ok: bool, tasks: &[TaskRun]) -> Result<(), String> {
    let (mut units, mut warms) = (Vec::new(), Vec::new());
    for task in tasks {
        let Some(test) = harness_test(&task.task) else { continue };
        let ran = task.outcome == "ran";
        let summary = summary_of(root, out, test, ran);
        units.extend(summary["units"].as_array().into_iter().flatten().cloned().map(|mut unit| {
            unit["cached"] = json!(!ran);
            unit
        }));
        warms.extend(summary["warms"].as_array().into_iter().flatten().cloned());
    }
    let file = out.join("summary.json");
    let text = serde_json::to_string_pretty(&json!({ "ok": ok, "sha": sha, "units": units, "warms": warms })).map_err(|why| why.to_string())?;
    std::fs::write(&file, text).map_err(|why| format!("{}: {why}", file.display()))
}

/// Copies what the targets print to stderr and reads the tests out of it.
fn reader(capture: Arc<Mutex<Capture>>, rows: JobRows) -> Reader {
    Box::new(move |output| ci_tests::tee(output, std::io::stderr(), &capture, |target, now_ms| ci_units::started(&rows, target, now_ms)))
}

/// CPU seconds (user and system) and bytes written to block devices by every child this process has waited for so far.
fn children_cost() -> (f64, u64) {
    // SAFETY: `getrusage` fills the struct it is given, for which all zeroes is a valid value.
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_CHILDREN, &mut usage);
        usage
    };
    let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    (secs(usage.ru_utime) + secs(usage.ru_stime), usage.ru_oublock as u64 * 512)
}

fn tenths(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn answer(p: &Parsed) -> Result<Value, String> {
    let (Some(name), Some(file)) = (p.val("job"), p.val("plan")) else { return Err("--job and --plan are required".into()) };
    let plan = Plan::read(Path::new(file))?;
    let job = plan.jobs.iter().find(|job| job.name == name).ok_or_else(|| format!("the plan has no job {name}"))?;
    let root = repo();
    let targets: Vec<&Planned> = plan.targets.iter().filter(|target| job.targets.contains(&target.id)).collect();
    let out = p.val("out").map_or_else(|| PathBuf::from(".agents/tmp/ci-run"), PathBuf::from);
    let out = if out.is_absolute() { out } else { root.join(out) };
    let env = if on_harness(job) {
        std::fs::create_dir_all(&out).map_err(|why| format!("{}: {why}", out.display()))?;
        harness_env(&plan.sha, &out)?
    } else {
        Vec::new()
    };

    let rows = JobRows::of_this_job(plan.targets.iter().map(|target| (target.id.clone(), target.suite.clone())));
    let capture = Arc::new(Mutex::new(Capture::default()));
    let request = Request { ids: &job.targets, fresh: targets.iter().any(|target| target.fresh), env, staged: false, reader: rows.clone().map(|rows| reader(capture.clone(), rows)) };
    let (started, (cpu_before, written_before)) = (Instant::now(), children_cost());
    let outcomes = wf_run::open(&root, PARALLEL).run(request)?;
    let (seconds, (cpu_after, written_after)) = (tenths(started.elapsed().as_secs_f64()), children_cost());
    let cpu_seconds = tenths(cpu_after - cpu_before);
    eprintln!("wf: targets cost {}", json!({ "target": name, "cpuSeconds": cpu_seconds, "writtenBytes": written_after.saturating_sub(written_before), "seconds": seconds }));

    let tasks = target_ledger::tasks_of(&outcomes);
    let flaky = rows.map(|rows| recorded(&rows, &tasks, cpu_seconds, &ci_tests::snapshot(&capture))).unwrap_or_default();
    let failed: Vec<&str> = outcomes.iter().filter(|o| !o.passed).map(|o| o.id.as_str()).collect();
    let ok = failed.is_empty() && flaky.is_empty();
    if on_harness(job) {
        write_summary(&root, &out, &plan.sha, ok, &tasks)?;
    }
    let ran = tasks.iter().filter(|task| task.outcome == "ran").count();
    Ok(json!({ "schema": "ci-run/1", "ok": ok, "job": name, "ran": ran, "replayed": tasks.len() - ran, "failed": failed, "flaky": flaky, "seconds": seconds, "expectedSeconds": job.seconds }))
}

/// Writes the job's rows. The answer is the tests that passed after they failed earlier in this job.
fn recorded(rows: &JobRows, tasks: &[TaskRun], cpu_seconds: f64, seen: &Captured) -> Vec<String> {
    let replayed: Vec<&str> = tasks.iter().filter(|task| task.outcome == "hit").map(|task| task.task.as_str()).collect();
    let tests = ci_tests::persist(rows, seen, &replayed);
    target_ledger::emit(rows, tasks, cpu_seconds, &tests);
    let flaky: Vec<String> = tests.iter().filter(|test| test.outcome == ci_tests::FLAKY).map(|test| format!("{} {}", test.unit, test.test)).collect();
    for test in &flaky {
        eprintln!("{}", ci_host::job::error_line("flaky test", &format!("{test} passed after failing earlier in this job: root-cause it, never rerun it")));
    }
    flaky
}

pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let (answer, code) = match answer(&p) {
        Ok(answer) => {
            let code = i32::from(answer["ok"] != true);
            (answer, code)
        }
        Err(error) => (json!({ "schema": "ci-run/1", "ok": false, "error": error, "next": NEXT }), 1),
    };
    println!("{answer}");
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, outcome: &'static str) -> TaskRun {
        TaskRun { task: id.into(), hash: "1".into(), outcome, ms: 1, passed: true, started_ms: 1, ended_ms: 2 }
    }

    #[test]
    fn given_a_test_that_ran_one_that_was_replayed_and_one_that_left_nothing_when_summed_up_then_each_unit_says_where_it_came_from() {
        // Given a recording of this run, one saved with an earlier pass, and a test without either
        let dir = tempfile::tempdir().unwrap();
        let (root, out) = (dir.path(), dir.path().join("out"));
        for (at, unit) in [("out/type/summary.json", "type"), (".e2e-results/browser/draw.json", "draw")] {
            std::fs::create_dir_all(root.join(at).parent().unwrap()).unwrap();
            std::fs::write(root.join(at), json!({"ok": true, "units": [{"test": unit}], "warms": [{"unit": unit}]}).to_string()).unwrap();
        }
        // When the job's summary is written
        write_summary(root, &out, "abc", true, &[task("e2e-type:e2e-browser", "ran"), task("e2e-draw:e2e-browser", "hit"), task("e2e-gone:e2e-browser", "ran"), task("web:export", "ran")]).unwrap();
        // Then it lists the two recordings, the second as saved
        let summary: Value = serde_json::from_str(&std::fs::read_to_string(out.join("summary.json")).unwrap()).unwrap();
        assert_eq!(summary["units"], json!([{"test": "type", "cached": false}, {"test": "draw", "cached": true}]));
        assert_eq!(summary["warms"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn given_a_missing_recording_when_read_then_the_note_names_the_file() {
        // Given no recording, when it is read, then it counts as failed and says which file is missing
        let dir = tempfile::tempdir().unwrap();
        let summary = summary_of(dir.path(), &dir.path().join("out"), ("t", "browser"), true);
        assert_eq!(summary["ok"], false);
        assert!(summary["note"].as_str().unwrap().ends_with("out/t/summary.json"), "{summary}");
    }
}
