//! `wf ci plan jobs`: the jobs of this run. It asks the build engine which targets CI runs and which of them passed before with the same inputs,
//! prices the others by what they took in earlier runs and groups them (`domain::jobs`). The plan file is what `wf ci run` and the report read;
//! the step outputs are, per group of jobs, whether it has one (`tests`) and its matrix (`tests_matrix`).
use super::e2e_tests::{git, head_sha, repo};
use crate::domain::jobs::{self, Job, Work};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use wf_bucket::ci_db::{self, Working};
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};
use wf_run::{Engine, Graph, Saved, Target};

const SPEC: Spec = Spec { values: &["sha", "plan-file", "db-file"], flags: &["github-output"], positional: Positional::None, ..Spec::NONE };
/// The one machine the workflow has jobs for.
const MACHINE: &str = "linux";

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Plan {
    pub sha: String,
    pub run: Option<String>,
    pub jobs: Vec<Job>,
    /// Every target that runs, longest first.
    pub targets: Vec<Planned>,
    /// The targets that passed before with the same inputs.
    pub saved: Vec<String>,
    /// The targets that need a machine no job has.
    pub elsewhere: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Planned {
    pub id: String,
    pub suite: String,
    pub hash: String,
    pub why: String,
    pub seconds: u64,
    /// False when no run has measured it and `seconds` is the default.
    pub measured: bool,
    /// It runs even with a saved pass.
    pub fresh: bool,
}

impl Plan {
    pub fn read(path: &Path) -> Result<Plan, String> {
        let text = std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))?;
        serde_json::from_str(&text).map_err(|why| format!("{} is no plan: {why}", path.display()))
    }
}

const FRESH: &str = "the commit asks for a fresh run";

/// Decides for every target CI runs whether it has to, and in which job. `fresh` says whether a group of jobs is to run even what passed.
fn plan(graph: &Graph, saved: &Saved, typical_s: &BTreeMap<String, u64>, fresh: impl Fn(&str) -> bool) -> Result<Plan, String> {
    let fresh: Vec<Option<&str>> = jobs::GROUPS.iter().filter(|group| group.after.is_some() && fresh(group.name)).map(|group| group.after).collect();
    let (mut plan, mut work) = (Plan::default(), Vec::new());
    for (target, suite) in graph.targets.iter().filter_map(|target| Some((target, target.suite.clone()?))) {
        if target.machine != MACHINE {
            plan.elsewhere.push(target.id.clone());
            continue;
        }
        let fresh = fresh.contains(&target.after.as_deref());
        let why = match saved {
            _ if fresh => FRESH.to_string(),
            Saved::Off(why) => why.clone(),
            Saved::Known(ids) if ids.contains(&target.id) => {
                plan.saved.push(target.id.clone());
                continue;
            }
            Saved::Known(_) => "no saved pass of these inputs".to_string(),
        };
        let measured = typical_s.get(&target.id).copied();
        let seconds = measured.unwrap_or(jobs::UNMEASURED_S);
        plan.targets.push(Planned { id: target.id.clone(), suite, hash: target.hash.clone(), why, seconds, measured: measured.is_some(), fresh });
        work.push(Work { id: target.id.clone(), package: target.package.clone(), after: target.after.clone(), tools: target.tools.clone(), alone: target.alone, seconds });
    }
    plan.targets.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.id.cmp(&b.id)));
    plan.jobs = jobs::group(&work)?;
    Ok(plan)
}

fn outputs(plan: &Plan) -> Vec<(String, String)> {
    jobs::GROUPS
        .iter()
        .flat_map(|group| {
            let own: Vec<&Job> = plan.jobs.iter().filter(|job| job.group == group.name).collect();
            let include: Vec<Value> = own.iter().map(|job| json!({"job": job.name, "tools": job.tools})).collect();
            [(group.name.to_string(), (!own.is_empty()).to_string()), (format!("{}_matrix", group.name), json!({ "include": include }).to_string())]
        })
        .collect()
}

/// The commit asks for its tests on `platform` to run even when they passed: an `E2E-Fresh: <platform>` (or `all`) trailer.
fn fresh_asked(platform: &str, sha: &str) -> bool {
    let asked = git(&["log", "-1", "--format=%(trailers:key=E2E-Fresh,valueonly)", sha]).unwrap_or_default();
    asked.lines().map(str::trim).any(|value| value == platform || value == "all")
}

/// What each target took in the runs the CI database holds. Without it the run is still planned, every target at the default price.
fn measured(file: Option<&str>) -> BTreeMap<String, u64> {
    let read = || {
        let work = file.map_or_else(Working::fetch, Working::open_file)?;
        ci_db::tasks_in(&work.path, None, Some("ran"))
    };
    match read() {
        Ok(tasks) => jobs::typical_s(tasks.into_iter().map(|task| (task.task, task.ms))),
        Err(why) => {
            wf_kit::wf_err!("::warning::no target has a measured time, so the jobs are sized by a default: {why}");
            BTreeMap::new()
        }
    }
}

fn summarize(plan: &Plan) {
    let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") else { return };
    let unmeasured = plan.targets.iter().filter(|target| !target.measured).count();
    let rows: String = plan.jobs.iter().map(|job| format!("| {} | {} | {} s | {} |\n", job.name, job.targets.len(), job.seconds, job.tools.iter().cloned().collect::<Vec<_>>().join(", "))).collect();
    let text = format!(
        "### The plan\n{} targets run in {} jobs, {} already passed with the same inputs, {unmeasured} have no measured time.\n\n| Job | Targets | Expected | Tools |\n|---|---|---|---|\n{rows}",
        plan.targets.len(),
        plan.jobs.len(),
        plan.saved.len()
    );
    let written = std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut file| std::io::Write::write_all(&mut file, text.as_bytes()));
    if let Err(why) = written {
        wf_kit::wf_err!("wf: the plan is missing from the step summary: {why}");
    }
}

fn answer(p: &Parsed) -> Result<Value, String> {
    let sha = p.val("sha").map_or_else(head_sha, str::to_string);
    let engine = wf_run::open(&repo(), 1);
    let (typical_s, graph) = std::thread::scope(|scope| {
        let times = scope.spawn(|| measured(p.val("db-file")));
        let graph = engine.targets();
        times.join().map_err(|_| "reading the measured times crashed".to_string()).and_then(|times| Ok((times, graph?)))
    })?;
    let candidates: Vec<&Target> = graph.targets.iter().filter(|target| target.suite.is_some() && target.machine == MACHINE).collect();
    if let Some(target) = candidates.iter().find(|target| target.hash.is_empty()) {
        return Err(format!("{} has no input hash, so it would run on every push", target.id));
    }
    let saved = engine.passed(&candidates)?;
    let mut plan = plan(&graph, &saved, &typical_s, |platform| fresh_asked(platform, &sha))?;
    plan.sha = sha;
    plan.run = std::env::var("GITHUB_RUN_ID").ok().filter(|run| !run.is_empty());
    if let Some(file) = p.val("plan-file") {
        std::fs::write(file, serde_json::to_string(&plan).map_err(|why| why.to_string())?).map_err(|why| format!("{file}: {why}"))?;
    }
    summarize(&plan);
    if p.flag("github-output") {
        super::ci_plan::github_output(&outputs(&plan))?;
    }
    Ok(json!({"schema": "ci-plan/1", "ok": true, "plan": "jobs", "run": plan.targets.len(), "saved": plan.saved.len(), "elsewhere": plan.elsewhere, "jobs": plan.jobs}))
}

pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let (answer, code) = match answer(&p) {
        Ok(answer) => (answer, 0),
        Err(error) => (json!({"schema": "ci-plan/1", "ok": false, "error": error, "next": "wf ci plan jobs --plan-file plan.json"}), 1),
    };
    println!("{answer}");
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn target(id: &str, more: Value) -> Target {
        let mut whole = json!({"id": id, "package": id.split(':').next(), "dir": "", "kind": "test", "files": [], "hash": format!("hash of {id}"), "suite": "unit"});
        whole.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        serde_json::from_value(whole).unwrap()
    }

    fn graph() -> Graph {
        Graph {
            files: vec![],
            targets: vec![
                target("a:unit", json!({"tools": ["rust"]})),
                target("b:unit", json!({})),
                target("a:build", json!({"suite": null})),
                target("e2e-x:e2e-android", json!({"suite": "e2e", "after": "eas-update", "alone": true})),
                target("e2e-x:e2e-ios", json!({"suite": "e2e", "machine": "macos"})),
            ],
        }
    }

    fn known(ids: &[&str]) -> Saved {
        Saved::Known(ids.iter().map(|id| id.to_string()).collect::<BTreeSet<_>>())
    }

    fn whys(plan: &Plan) -> Vec<(&str, &str)> {
        plan.targets.iter().map(|target| (target.id.as_str(), target.why.as_str())).collect()
    }

    #[test]
    fn given_saved_passes_when_a_run_is_planned_then_only_what_ci_runs_and_never_passed_gets_a_job() {
        // Given three tests a Linux machine runs, two of which passed, a build and a test for a Mac
        // When the run is planned
        let plan = plan(&graph(), &known(&["a:unit", "e2e-x:e2e-android"]), &BTreeMap::new(), |_| false).unwrap();
        // Then the third is the whole run, the build is not asked for and the Mac's test is listed as not run
        assert_eq!(whys(&plan), [("b:unit", "no saved pass of these inputs")]);
        assert_eq!((plan.jobs.len(), plan.saved.len(), plan.elsewhere), (1, 2, vec!["e2e-x:e2e-ios".to_string()]));
    }

    #[test]
    fn given_a_commit_that_asks_for_fresh_android_tests_when_planned_then_those_run_although_they_passed() {
        // Given everything passed before
        let saved = known(&["a:unit", "b:unit", "e2e-x:e2e-android"]);
        // When the commit asks for a fresh run on Android, then only that test runs
        let plan = plan(&graph(), &saved, &BTreeMap::new(), |platform| platform == "android").unwrap();
        assert_eq!(whys(&plan), [("e2e-x:e2e-android", FRESH)]);
        assert!(plan.targets[0].fresh);
    }

    #[test]
    fn given_the_store_is_switched_off_when_planned_then_everything_runs_and_says_why() {
        // Given a store past its spending stop, when the run is planned, then every test runs for that reason
        let plan = plan(&graph(), &Saved::Off("r2 reached its spending stop".into()), &BTreeMap::new(), |_| false).unwrap();
        assert_eq!(plan.targets.len(), 3);
        assert!(plan.targets.iter().all(|target| target.why == "r2 reached its spending stop"));
    }

    #[test]
    fn given_measured_and_unmeasured_targets_when_planned_then_each_says_whether_its_time_was_measured() {
        // Given one target with a measured time, when the run is planned, then the other has the default and says so
        let plan = plan(&graph(), &known(&["e2e-x:e2e-android"]), &BTreeMap::from([("a:unit".to_string(), 90)]), |_| false).unwrap();
        assert_eq!(plan.targets.iter().map(|target| (target.id.as_str(), target.seconds, target.measured)).collect::<Vec<_>>(), [("a:unit", 90, true), ("b:unit", jobs::UNMEASURED_S, false)]);
    }

    #[test]
    fn given_a_plan_when_the_outputs_are_made_then_a_group_with_no_job_is_false_with_an_empty_matrix() {
        // Given a run of ordinary tests only
        let plan = plan(&graph(), &known(&["e2e-x:e2e-android"]), &BTreeMap::new(), |_| false).unwrap();
        // When its outputs are made
        let out: BTreeMap<String, String> = outputs(&plan).into_iter().collect();
        // Then the one job names what it installs and the device job does not start
        assert_eq!((out["tests"].as_str(), out["tests_matrix"].as_str()), ("true", r#"{"include":[{"job":"tests 1/1","tools":["rust"]}]}"#));
        assert_eq!((out["android"].as_str(), out["android_matrix"].as_str()), ("false", r#"{"include":[]}"#));
    }
}
