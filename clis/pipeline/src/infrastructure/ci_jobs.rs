//! `wf ci plan jobs`: the jobs of this run. It asks the build engine which targets CI runs and which of them passed before with the same inputs,
//! prices the others by what they took in earlier runs and groups them (`domain::jobs`). The plan file is what `wf ci run` and the report read;
//! the step outputs are, per group of jobs, whether it has one (`tests`) and its matrix (`tests_matrix`).
use super::e2e_tests::{git, head_sha, repo};
use crate::domain::jobs::{self, Job, Work};
use crate::domain::reasons::{self, LastRun, Reason};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use wf_bucket::ci_db::{self, CiPlan, CiPlanJob, CiPlanRows, CiPlanTarget, LedgerTask, Working};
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
    /// The first files it reads that changed since it last ran, and how many did.
    #[serde(default)]
    pub changed: Vec<String>,
    #[serde(default)]
    pub changed_count: usize,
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

/// What the CI database knows of each target: its typical seconds and its newest run.
#[derive(Default)]
struct History {
    typical_s: BTreeMap<String, u64>,
    last: BTreeMap<String, LastRun>,
}

impl History {
    /// `tasks` are what earlier runs ran, oldest first.
    fn of(tasks: Vec<LedgerTask>) -> Self {
        let last = tasks.iter().map(|task| (task.task.clone(), LastRun { hash: task.hash.clone(), sha: task.sha.clone(), passed: task.passed })).collect();
        History { typical_s: jobs::typical_s(tasks.into_iter().map(|task| (task.task, task.ms))), last }
    }
}

/// The files that differ between two commits of this checkout.
type Changes = BTreeMap<String, BTreeSet<String>>;

/// Decides for every target CI runs whether it has to, and in which job. `fresh` says whether a group of jobs is to run even what passed.
fn plan(graph: &Graph, saved: &Saved, history: &History, changes: &Changes, fresh: impl Fn(&str) -> bool) -> Result<Plan, String> {
    let fresh: Vec<Option<&str>> = jobs::GROUPS.iter().filter(|group| group.after.is_some() && fresh(group.name)).map(|group| group.after).collect();
    let (mut plan, mut work) = (Plan::default(), Vec::new());
    for (target, suite) in graph.targets.iter().filter_map(|target| Some((target, target.suite.clone()?))) {
        if target.machine != MACHINE {
            plan.elsewhere.push(target.id.clone());
            continue;
        }
        let fresh = fresh.contains(&target.after.as_deref());
        let reason = match saved {
            _ if fresh => Reason::plain(FRESH),
            Saved::Off(why) => Reason::plain(why),
            Saved::Known(ids) if ids.contains(&target.id) => {
                plan.saved.push(target.id.clone());
                continue;
            }
            Saved::Known(_) => {
                let last = history.last.get(&target.id);
                let files = target.files.iter().filter_map(|&at| graph.files.get(at as usize)).map(String::as_str);
                reasons::of(&target.hash, files, last, last.and_then(|last| changes.get(&last.sha)))
            }
        };
        let measured = history.typical_s.get(&target.id).copied();
        let seconds = measured.unwrap_or(jobs::UNMEASURED_S);
        plan.targets.push(Planned { id: target.id.clone(), suite, hash: target.hash.clone(), why: reason.why, changed: reason.changed, changed_count: reason.changed_count, seconds, measured: measured.is_some(), fresh });
        work.push(Work { id: target.id.clone(), package: target.package.clone(), after: target.after.clone(), tools: target.tools.clone().unwrap_or_default(), alone: target.alone, seconds });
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

/// What changed between `sha` and each commit a target last ran at. A commit this checkout does not have is left out.
fn changes(history: &History, sha: &str) -> Changes {
    let commits: BTreeSet<&str> = history.last.values().map(|last| last.sha.as_str()).filter(|commit| !commit.is_empty()).collect();
    commits.into_iter().filter_map(|commit| Some((commit.to_string(), git(&["diff", "--name-only", "--no-renames", commit, sha])?.lines().map(str::to_string).collect()))).collect()
}

/// The plan as the CI database keeps it: every target CI knows with the decision about it, the jobs, and the settings they were made with.
fn rows(plan: &Plan, graph: &Graph, saved: &Saved, run: &str, ts: i64) -> CiPlanRows {
    let whole = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
    let job_of: BTreeMap<&str, &str> = plan.jobs.iter().flat_map(|job| job.targets.iter().map(|target| (target.as_str(), job.name.as_str()))).collect();
    let ran = plan.targets.iter().map(|target| CiPlanTarget {
        run_id: run.into(),
        target: target.id.clone(),
        hash: target.hash.clone(),
        suite: target.suite.clone(),
        job: job_of.get(target.id.as_str()).map(|job| job.to_string()),
        decision: "run".into(),
        why: target.why.clone(),
        changed: target.changed.clone(),
        changed_count: whole(target.changed_count as u64),
        seconds: Some(whole(target.seconds)),
        measured: target.measured,
        fresh: target.fresh,
    });
    let known: BTreeMap<&str, &Target> = graph.targets.iter().map(|target| (target.id.as_str(), target)).collect();
    let left_out = |ids: &[String], decision: &str, why: &str| -> Vec<CiPlanTarget> {
        let target = |id: &String| {
            let target = known.get(id.as_str())?;
            Some(CiPlanTarget {
                run_id: run.into(), target: id.clone(), hash: target.hash.clone(), suite: target.suite.clone().unwrap_or_default(), job: None, decision: decision.into(), why: why.into(), changed: vec![],
                changed_count: 0, seconds: None, measured: false, fresh: false,
            })
        };
        ids.iter().filter_map(target).collect()
    };
    let saved_targets = left_out(&plan.saved, "saved", "an earlier pass had the same inputs");
    let elsewhere = left_out(&plan.elsewhere, "elsewhere", "no job has the machine it needs");
    CiPlanRows {
        plan: CiPlan {
            run_id: run.into(),
            sha: plan.sha.clone(),
            ts,
            work_s: whole(jobs::WORK_S),
            at_once: whole(jobs::AT_ONCE as u64),
            unmeasured_s: whole(jobs::UNMEASURED_S),
            cache_off: if let Saved::Off(why) = saved { Some(why.clone()) } else { None },
        },
        jobs: plan
            .jobs
            .iter()
            .map(|job| CiPlanJob {
                run_id: run.into(),
                job: job.name.clone(),
                job_group: job.group.clone(),
                tools: job.tools.iter().cloned().collect(),
                seconds: whole(job.seconds),
                install_s: whole(jobs::install_s(job.tools.iter().map(String::as_str))),
            })
            .collect(),
        targets: ran.chain(saved_targets).chain(elsewhere).collect(),
    }
}

/// Keeps the plan for the report job to merge. A plan that cannot be kept is missing from the dashboard and stops nothing.
fn keep(plan: &Plan, graph: &Graph, saved: &Saved) {
    let Some(run) = &plan.run else { return };
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| i64::try_from(now.as_secs()).unwrap_or(0));
    if let Err(why) = ci_db::record_plan_local(&rows(plan, graph, saved, run, ts)) {
        wf_kit::wf_err!("::warning::the plan is missing from the CI database: {why}");
    }
}

/// What the CI database says about earlier runs. Without it the run is still planned, every target at the default price.
fn history(file: Option<&str>) -> History {
    let read = || {
        let work = file.map_or_else(Working::fetch, Working::open_file)?;
        ci_db::tasks_in(&work.path, None, Some("ran"))
    };
    match read() {
        Ok(tasks) => History::of(tasks),
        Err(why) => {
            wf_kit::wf_err!("::warning::no target has a measured time, so the jobs are sized by a default: {why}");
            History::default()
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
    let ((history, changes), graph) = std::thread::scope(|scope| {
        let earlier = scope.spawn(|| {
            let history = history(p.val("db-file"));
            let changes = changes(&history, &sha);
            (history, changes)
        });
        let graph = engine.targets();
        earlier.join().map_err(|_| "reading the earlier runs crashed".to_string()).and_then(|earlier| Ok((earlier, graph?)))
    })?;
    wf_run::declared(&graph)?;
    let candidates: Vec<&Target> = graph.targets.iter().filter(|target| target.suite.is_some() && target.machine == MACHINE).collect();
    if let Some(target) = candidates.iter().find(|target| target.hash.is_empty()) {
        return Err(format!("{} has no input hash, so it would run on every push", target.id));
    }
    let saved = engine.passed(&candidates)?;
    let mut plan = plan(&graph, &saved, &history, &changes, |platform| fresh_asked(platform, &sha))?;
    plan.sha = sha;
    plan.run = std::env::var("GITHUB_RUN_ID").ok().filter(|run| !run.is_empty());
    if let Some(file) = p.val("plan-file") {
        std::fs::write(file, serde_json::to_string(&plan).map_err(|why| why.to_string())?).map_err(|why| format!("{file}: {why}"))?;
    }
    keep(&plan, &graph, &saved);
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
        let plan = plan(&graph(), &known(&["a:unit", "e2e-x:e2e-android"]), &History::default(), &Changes::new(), |_| false).unwrap();
        // Then the third is the whole run, the build is not asked for and the Mac's test is listed as not run
        assert_eq!(whys(&plan), [("b:unit", "no earlier run is known")]);
        assert_eq!((plan.jobs.len(), plan.saved.len(), plan.elsewhere), (1, 2, vec!["e2e-x:e2e-ios".to_string()]));
    }

    #[test]
    fn given_a_commit_that_asks_for_fresh_android_tests_when_planned_then_those_run_although_they_passed() {
        // Given everything passed before
        let saved = known(&["a:unit", "b:unit", "e2e-x:e2e-android"]);
        // When the commit asks for a fresh run on Android, then only that test runs
        let plan = plan(&graph(), &saved, &History::default(), &Changes::new(), |platform| platform == "android").unwrap();
        assert_eq!(whys(&plan), [("e2e-x:e2e-android", FRESH)]);
        assert!(plan.targets[0].fresh);
    }

    #[test]
    fn given_the_store_is_switched_off_when_planned_then_everything_runs_and_says_why() {
        // Given a store past its spending stop, when the run is planned, then every test runs for that reason
        let plan = plan(&graph(), &Saved::Off("r2 reached its spending stop".into()), &History::default(), &Changes::new(), |_| false).unwrap();
        assert_eq!(plan.targets.len(), 3);
        assert!(plan.targets.iter().all(|target| target.why == "r2 reached its spending stop"));
    }

    #[test]
    fn given_measured_and_unmeasured_targets_when_planned_then_each_says_whether_its_time_was_measured() {
        // Given one target with a measured time, when the run is planned, then the other has the default and says so
        let measured = History { typical_s: BTreeMap::from([("a:unit".to_string(), 90)]), ..History::default() };
        let plan = plan(&graph(), &known(&["e2e-x:e2e-android"]), &measured, &Changes::new(), |_| false).unwrap();
        assert_eq!(plan.targets.iter().map(|target| (target.id.as_str(), target.seconds, target.measured)).collect::<Vec<_>>(), [("a:unit", 90, true), ("b:unit", jobs::UNMEASURED_S, false)]);
    }

    #[test]
    fn given_a_plan_when_the_outputs_are_made_then_a_group_with_no_job_is_false_with_an_empty_matrix() {
        // Given a run of ordinary tests only
        let plan = plan(&graph(), &known(&["e2e-x:e2e-android"]), &History::default(), &Changes::new(), |_| false).unwrap();
        // When its outputs are made
        let out: BTreeMap<String, String> = outputs(&plan).into_iter().collect();
        // Then the one job names what it installs and the device job does not start
        assert_eq!((out["tests"].as_str(), out["tests_matrix"].as_str()), ("true", r#"{"include":[{"job":"tests 1/1","tools":["rust"]}]}"#));
        assert_eq!((out["android"].as_str(), out["android_matrix"].as_str()), ("false", r#"{"include":[]}"#));
    }

    #[test]
    fn given_a_changed_file_when_a_run_is_planned_then_the_target_names_it_and_the_database_keeps_every_decision() {
        // Given a target that last ran at an earlier commit and reads the one of two files changed since, one that passed and one for a Mac
        let mut graph = graph();
        graph.files = vec!["a.rs".into(), "b.rs".into()];
        graph.targets = vec![target("a:unit", json!({"tools": ["rust"], "files": [1]})), target("b:unit", json!({})), target("e2e-x:e2e-ios", json!({"suite": "e2e", "machine": "macos"}))];
        let history = History::of(vec![
            LedgerTask { task: "a:unit".into(), hash: "older".into(), sha: "first".into(), passed: true, ms: 90_000, ..LedgerTask::default() },
            LedgerTask { task: "a:unit".into(), hash: "old".into(), sha: "second".into(), passed: true, ms: 90_000, ..LedgerTask::default() },
        ]);
        let changes = Changes::from([("second".to_string(), BTreeSet::from(["b.rs".to_string(), "c.rs".to_string()]))]);
        let saved = known(&["b:unit"]);
        // When the run is planned and turned into rows
        let plan = plan(&graph, &saved, &history, &changes, |_| false).unwrap();
        let rows = rows(&plan, &graph, &saved, "7", 5);
        // Then each target has its decision, and the one that runs names the file, its job and its measured time
        let seen: Vec<_> = rows.targets.iter().map(|t| (t.target.as_str(), t.decision.as_str(), t.why.as_str(), t.changed.clone(), t.job.as_deref(), t.seconds)).collect();
        assert_eq!(
            seen,
            [
                ("a:unit", "run", "1 file it reads changed since second", vec!["b.rs".to_string()], Some("tests 1/1"), Some(90)),
                ("b:unit", "saved", "an earlier pass had the same inputs", vec![], None, None),
                ("e2e-x:e2e-ios", "elsewhere", "no job has the machine it needs", vec![], None, None),
            ]
        );
        assert_eq!((rows.jobs[0].job_group.as_str(), rows.jobs[0].install_s, rows.plan.cache_off), ("tests", 15, None));
    }
}
