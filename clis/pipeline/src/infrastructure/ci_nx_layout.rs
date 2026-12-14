//! `wf ci layout [--cold] [--cap 20] [--setup 30]`: the CI jobs the Nx task graph asks for. The nodes are the Nx tasks CI runs (project x target) with
//! Nx's own task edges, weighted by what the CI database says each costs; tasks tied by an edge are one unit (run in order on one runner), units are packed
//! into the fewest runners that finish first under the cap, and each runner's job is named after the commands and packages it runs. Pure core, one verb around it.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["cap", "setup", "days", "spec-out"], flags: &["cold"], positional: Positional::None, ..Spec::NONE };
const TEMPLATES: &str = include_str!("../../data/ci-step-templates.json");
/// The generated workflow runs beside the committed one only when asked: a commit message with the marker, or a manual dispatch.
const GENERATED_WHEN: &str = "github.event_name == 'workflow_dispatch' || contains(github.event.head_commit.message, '[ci:generated]')";
const DEFAULT_CAP: usize = 20;
const MACOS_CAP: usize = 5;
const DEFAULT_SETUP_S: f64 = 30.0;
const UNKNOWN_TASK_S: f64 = 5.0;
const NX_GRAPH_DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub cost_s: f64,
    pub deps: Vec<usize>,
}

/// Tasks that depend on each other: they run in one job, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub tasks: Vec<usize>,
    pub cost_s: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bin {
    pub units: Vec<usize>,
    pub work_s: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub units: Vec<Unit>,
    pub bins: Vec<Bin>,
    pub finish_s: f64,
    pub total_s: f64,
    /// No layout under the cap finishes before this: the largest unit, or all the work spread over every slot.
    pub floor_s: f64,
}

/// The weakly connected components of the task graph, in the order of their first task.
pub fn units(tasks: &[Task]) -> Vec<Unit> {
    let mut parent: Vec<usize> = (0..tasks.len()).collect();
    fn root(parent: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while parent[r] != r {
            r = parent[r];
        }
        let mut at = i;
        while parent[at] != r {
            let next = parent[at];
            parent[at] = r;
            at = next;
        }
        r
    }
    for (i, t) in tasks.iter().enumerate() {
        for d in &t.deps {
            let (a, b) = (root(&mut parent, i), root(&mut parent, *d));
            if a != b {
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..tasks.len() {
        let r = root(&mut parent, i);
        by_root.entry(r).or_default().push(i);
    }
    by_root.into_values().map(|ts| Unit { cost_s: ts.iter().map(|t| tasks[*t].cost_s).sum(), tasks: ts }).collect()
}

/// Longest-processing-time packing of the units into `k` bins, heaviest bin first.
fn pack(units: &[Unit], k: usize) -> Vec<Bin> {
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|a, b| units[*b].cost_s.total_cmp(&units[*a].cost_s).then(a.cmp(b)));
    let mut bins = vec![Bin { units: Vec::new(), work_s: 0.0 }; k.max(1)];
    for u in order {
        let lightest = (0..bins.len()).min_by(|a, b| bins[*a].work_s.total_cmp(&bins[*b].work_s).then(a.cmp(b))).unwrap_or(0);
        bins[lightest].units.push(u);
        bins[lightest].work_s += units[u].cost_s;
    }
    bins.retain(|b| !b.units.is_empty());
    bins.sort_by(|a, b| b.work_s.total_cmp(&a.work_s));
    bins
}

/// The packing with the earliest finish under `cap` runners that each pay `setup_s`; the fewest runners among equals.
pub fn plan(tasks: &[Task], setup_s: f64, cap: usize) -> Plan {
    let units = units(tasks);
    let total_s: f64 = units.iter().map(|u| u.cost_s).sum();
    let largest = units.iter().map(|u| u.cost_s).fold(0.0, f64::max);
    let cap = cap.max(1);
    let floor_s = setup_s + largest.max(total_s / cap as f64);
    let mut best: Option<(f64, Vec<Bin>)> = None;
    for k in 1..=cap.min(units.len().max(1)) {
        let bins = pack(&units, k);
        let finish = setup_s + bins.first().map_or(0.0, |b| b.work_s);
        if best.as_ref().is_none_or(|(f, _)| finish < *f - 1e-9) {
            best = Some((finish, bins));
        }
    }
    let (finish_s, bins) = best.unwrap_or((setup_s, Vec::new()));
    Plan { units, bins, finish_s, total_s, floor_s }
}

fn split(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or((id, ""))
}

/// The toolchain a task needs. Each class pays its own setup and keeps its own caches, so tasks of different classes never share a job.
fn class(id: &str) -> &'static str {
    let target = split(id).1;
    match target {
        "e2e-ios" => "macos",
        "e2e-android" => "android",
        "e2e-browser" => "browser",
        t if t.starts_with("cargo-e2e") || t.starts_with("cargo-integration") || t.starts_with("replay-") => "service",
        t if t.starts_with("cargo-") => "rust",
        _ => "node",
    }
}

/// The runner a class runs on: the simulator needs macOS, everything else Linux.
fn runner(class_name: &str) -> &'static str {
    if class_name == "macos" {
        "macos"
    } else {
        "linux"
    }
}

/// The tasks of one class with their edges renumbered; an edge that leaves the class is dropped (it is a job-level `needs`).
fn in_class(tasks: &[Task], class_name: &str) -> Vec<Task> {
    let keep: Vec<usize> = (0..tasks.len()).filter(|i| class(&tasks[*i].id) == class_name).collect();
    let at = |old: usize| keep.iter().position(|k| *k == old);
    keep.iter().map(|k| Task { id: tasks[*k].id.clone(), cost_s: tasks[*k].cost_s, deps: tasks[*k].deps.iter().filter_map(|d| at(*d)).collect() }).collect()
}

/// Shares a runner cap among classes: one each, then each next runner to the class whose runners carry the most work.
pub fn share_cap(work_s: &[f64], cap: usize) -> Vec<usize> {
    let mut k = vec![1usize; work_s.len()];
    for _ in work_s.len()..cap.max(work_s.len()) {
        let busiest = (0..work_s.len()).max_by(|a, b| (work_s[*a] / k[*a] as f64).total_cmp(&(work_s[*b] / k[*b] as f64)));
        if let Some(i) = busiest {
            k[i] += 1;
        }
    }
    k
}

/// `typecheck, lint, test:unit · feature-dashboards, feature-profile +3`: the commands, then the packages, a long list cut to a stable count.
pub fn name(tasks: &[Task], members: &[usize]) -> String {
    let mut targets: BTreeSet<&str> = BTreeSet::new();
    let mut projects: BTreeSet<&str> = BTreeSet::new();
    for m in members {
        let (project, target) = split(&tasks[*m].id);
        targets.insert(target);
        projects.insert(project);
    }
    let shown: Vec<&str> = projects.iter().copied().take(3).collect();
    let more = projects.len() - shown.len();
    let commands: Vec<&str> = targets.iter().copied().take(4).collect();
    let tail = if targets.len() > commands.len() { format!(" +{}", targets.len() - commands.len()) } else { String::new() };
    format!("{}{} · {}{}", commands.join(", "), tail, shown.join(", "), if more > 0 { format!(" +{more}") } else { String::new() })
}

fn read_graph(path: &std::path::Path) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let ids: Vec<String> = doc["tasks"]["tasks"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    let deps = ids.iter().map(|id| doc["tasks"]["dependencies"][id].as_array().map(|a| a.iter().filter_map(|d| d.as_str().map(String::from)).collect()).unwrap_or_default()).collect();
    Ok((ids, deps))
}

/// What the CI database knows of each task: (seconds of one run, share of pushes that ran it instead of replaying it).
fn costs(days: f64) -> Result<BTreeMap<String, (f64, f64)>, String> {
    let since = if days > 0.0 { format!("WHERE ts > (SELECT MAX(ts) FROM CI_TASK) - {}", (days * 86400.0) as i64) } else { String::new() };
    let rows = super::ci_db_verb::rows(&format!("SELECT task, SUM(outcome='ran') AS ran, COUNT(*) AS n, AVG(CASE WHEN outcome='ran' THEN ms END) AS avg_ms FROM CI_TASK {since} GROUP BY task"))?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let (task, ran, n) = (r["task"].as_str()?, r["ran"].as_f64()?, r["n"].as_f64()?);
            Some((task.to_string(), (r["avg_ms"].as_f64().unwrap_or(0.0) / 1000.0, if n > 0.0 { ran / n } else { 1.0 })))
        })
        .collect())
}

fn targets_run(costs: &BTreeMap<String, (f64, f64)>) -> BTreeSet<String> {
    costs.keys().filter_map(|t| t.split_once(':').map(|(_, target)| target.to_string())).collect()
}

fn layout(rest: &[String]) -> Option<i32> {
    let parsed = parse_spec(rest, &SPEC)?;
    let fail = |why: String| {
        println!("{}", json!({"ok": false, "error": why, "next": "wf ci layout --cap 20 --setup 30"}));
        Some(1)
    };
    let cap = parsed.val("cap").and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_CAP);
    let setup_s = parsed.val("setup").and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_SETUP_S);
    let days = parsed.val("days").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let table = match costs(days) {
        Ok(t) => t,
        Err(e) => return fail(format!("the task costs come from the CI database: {e}")),
    };
    let dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => return fail(e.to_string()),
    };
    let file = dir.path().join("tasks.json");
    let targets: Vec<String> = targets_run(&table).into_iter().collect();
    let child = std::process::Command::new("pnpm")
        .args(["exec", "nx", "run-many", "-t", &targets.join(","), &format!("--graph={}", file.display())])
        .env("NX_DAEMON", "false")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => return fail(format!("could not start nx run-many --graph: {error}")),
    };
    match waits::wait_until("Nx writes the task graph", NX_GRAPH_DEADLINE, || child.try_wait().transpose()) {
        Ok(Ok(status)) if status.success() => {}
        Ok(result) => return fail(format!("nx run-many --graph failed: {result:?}")),
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return fail(error.to_string());
        }
    }
    let (ids, deps) = match read_graph(&file) {
        Ok(g) => g,
        Err(e) => return fail(e),
    };
    let index: BTreeMap<&str, usize> = ids.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let tasks: Vec<Task> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let (cold, share) = table.get(id).copied().unwrap_or((UNKNOWN_TASK_S, 1.0));
            Task { id: id.clone(), cost_s: if parsed.flag("cold") { cold } else { cold * share }, deps: deps[i].iter().filter_map(|d| index.get(d.as_str()).copied()).collect() }
        })
        .collect();
    let parts: Vec<(&str, Vec<Task>)> = ["rust", "service", "node", "browser", "android", "macos"].iter().map(|c| (*c, in_class(&tasks, c))).filter(|(_, t)| !t.is_empty()).collect();
    let mut caps: BTreeMap<&str, usize> = BTreeMap::new();
    for runner_name in ["linux", "macos"] {
        let members: Vec<&(&str, Vec<Task>)> = parts.iter().filter(|(c, _)| runner(c) == runner_name).collect();
        let work: Vec<f64> = members.iter().map(|(_, t)| t.iter().map(|x| x.cost_s).sum()).collect();
        let runner_cap = if runner_name == "macos" { MACOS_CAP } else { cap };
        for ((c, _), k) in members.iter().zip(share_cap(&work, runner_cap)) {
            caps.insert(c, k);
        }
    }
    let templates: Value = serde_json::from_str(TEMPLATES).unwrap_or(Value::Null);
    let mut specs: Vec<Value> = Vec::new();
    let lanes: Vec<Value> = parts
        .iter()
        .map(|(class_name, part)| {
            let lane_cap = caps[class_name];
            let plan = plan(part, setup_s, lane_cap);
            let jobs: Vec<Value> = plan
                .bins
                .iter()
                .enumerate()
                .map(|(n, b)| {
                    let members: Vec<usize> = b.units.iter().flat_map(|u| plan.units[*u].tasks.clone()).collect();
                    let job_name = name(part, &members);
                    specs.push(job_spec(class_name, n, &job_name, part, &members, &templates));
                    json!({ "name": job_name, "tasks": members.len(), "work_s": (b.work_s * 10.0).round() / 10.0 })
                })
                .collect();
            let largest = plan.units.iter().max_by(|a, b| a.cost_s.total_cmp(&b.cost_s)).map(|u| u.tasks.iter().map(|t| part[*t].id.clone()).collect::<Vec<_>>());
            json!({ "class": class_name, "runner": runner(class_name), "cap": lane_cap, "tasks": part.len(), "total_work_s": plan.total_s.round(), "jobs": jobs.len(), "finish_s": plan.finish_s.round(), "floor_s": plan.floor_s.round(), "largest_unit": largest, "layout": jobs })
        })
        .collect();
    if let Some(out) = parsed.val("spec-out") {
        let plan_job = json!({"id": "plan", "runs_on": "ubuntu-24.04", "when": GENERATED_WHEN, "steps": [{"uses": "actions/checkout@11d5960a326750d5838078e36cf38b85af677262", "with": {"fetch-depth": 0}}]});
        let all: Vec<Value> = std::iter::once(plan_job).chain(build_specs()).chain(specs).collect();
        if let Err(e) = std::fs::write(out, serde_json::to_string_pretty(&all).unwrap_or_default()) {
            return fail(format!("could not write {out}: {e}"));
        }
    }
    println!(
        "{}",
        json!({ "ok": true, "tasks": tasks.len(), "known_costs": tasks.iter().filter(|t| table.contains_key(&t.id)).count(), "cost_model": if parsed.flag("cold") { "cold" } else { "expected" }, "setup_s": setup_s, "lanes": lanes })
    );
    Some(0)
}

/// The jobs that build `wf` once per architecture; every layout job of a class downloads the artifact its setup names.
pub fn build_specs() -> Vec<Value> {
    let build = |id: &str, runs_on: &str, artifact: &str| {
        json!({"id": id, "runs_on": runs_on, "when": GENERATED_WHEN, "steps": [
            {"uses": "actions/checkout@11d5960a326750d5838078e36cf38b85af677262", "with": {"fetch-depth": 0, "clean": false}},
            {"uses": "./.github/actions/setup-job", "with": {"job": id, "wf-source": "none", "install": "false", "apt-packages": "build-essential musl-tools", "ts-client-id": "${{ secrets.TS_HOSTED_OAUTH_CLIENT_ID }}", "ts-secret": "${{ secrets.TS_HOSTED_OAUTH_CLIENT_SECRET }}"}},
            {"name": "This commit's wf", "uses": "./.github/actions/build-wf", "with": {"name": artifact, "upload": true}}
        ]})
    };
    vec![build("wf-build", "ubuntu-24.04", "clis"), build("wf-build-arm", "ubuntu-24.04-arm", "clis-arm")]
}

/// One job spec of `wf ci generate` per layout job: the class's template (runner, setup, tools) around one `nx run-many` per target, each over exactly the projects of that target in the job.
pub fn job_spec(class_name: &str, index: usize, name: &str, tasks: &[Task], members: &[usize], templates: &Value) -> Value {
    let template = &templates[class_name];
    let id = format!("{class_name}-{}", index + 1);
    let mut by_target: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for m in members {
        let (project, target) = split(&tasks[*m].id);
        by_target.entry(target).or_default().push(project);
    }
    let mut setup = serde_json::Map::new();
    setup.insert("job".into(), json!(id));
    for (k, v) in template["setup"].as_object().into_iter().flatten() {
        setup.insert(k.clone(), v.clone());
    }
    let mut steps = vec![json!({"uses": "actions/checkout@11d5960a326750d5838078e36cf38b85af677262", "with": {"fetch-depth": 0, "clean": false}}), json!({"uses": "./.github/actions/setup-job", "with": setup})];
    if template["tools"].as_object().is_some_and(|t| !t.is_empty()) {
        steps.push(json!({"uses": "./.github/actions/install-test-deps", "with": template["tools"]}));
    }
    for (target, projects) in by_target {
        let mut projects = projects;
        projects.sort_unstable();
        steps.push(json!({"name": target, "run": format!("pnpm exec nx run-many -t {target} -p {}", projects.join(","))}));
    }
    let build = if class_name == "macos" { "wf-build-arm" } else { "wf-build" };
    json!({"id": id, "name": name, "runs_on": template["runs_on"], "needs": [build], "when": GENERATED_WHEN, "steps": steps})
}

/// `wf ci layout`.
pub fn run(verb: &str, rest: &[String]) -> Option<i32> {
    (verb == "layout").then(|| layout(rest)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, cost_s: f64, deps: &[usize]) -> Task {
        Task { id: id.to_string(), cost_s, deps: deps.to_vec() }
    }

    #[test]
    fn given_tasks_tied_by_an_edge_when_united_then_they_are_one_unit_and_the_rest_stand_alone() {
        // Given a build with a test that needs it, and two lone tasks
        let tasks = [task("a:build", 10.0, &[]), task("a:e2e", 20.0, &[0]), task("b:lint", 1.0, &[]), task("c:lint", 1.0, &[])];

        // When the units are made
        let units = units(&tasks);

        // Then the pair is one unit costing both, in the order of its first task
        assert_eq!(units.iter().map(|u| (u.tasks.clone(), u.cost_s)).collect::<Vec<_>>(), vec![(vec![0, 1], 30.0), (vec![2], 1.0), (vec![3], 1.0)]);
    }

    #[test]
    fn given_one_heavy_unit_and_many_light_ones_when_planned_then_the_light_ones_share_runners_and_the_floor_is_the_heavy_one() {
        // Given one 100 s unit and ten 5 s units, setup 30 s, cap 20
        let mut tasks = vec![task("heavy:e2e", 100.0, &[])];
        tasks.extend((0..10).map(|i| task(&format!("p{i}:lint"), 5.0, &[])));

        // When planned
        let plan = plan(&tasks, 30.0, 20);

        // Then the run ends when the heavy unit does, no light task adds a runner beyond need, and nothing can beat the floor
        assert_eq!(plan.finish_s, 130.0);
        assert_eq!(plan.floor_s, 130.0);
        assert!(plan.bins.len() <= 2, "{} runners", plan.bins.len());
    }

    #[test]
    fn given_equal_units_and_a_small_cap_when_planned_then_the_cap_is_never_exceeded() {
        // Given eight 10 s units and a cap of 3
        let tasks: Vec<Task> = (0..8).map(|i| task(&format!("p{i}:test"), 10.0, &[])).collect();

        // When planned
        let plan = plan(&tasks, 30.0, 3);

        // Then at most three runners are used and the heaviest holds three units
        assert!(plan.bins.len() <= 3);
        assert_eq!(plan.bins[0].work_s, 30.0);
    }

    #[test]
    fn given_a_runner_s_tasks_when_named_then_the_commands_come_first_and_a_long_package_list_is_cut() {
        // Given tasks of two commands over five packages
        let tasks: Vec<Task> = ["a", "b", "c", "d", "e"].iter().flat_map(|p| [task(&format!("{p}:lint"), 1.0, &[]), task(&format!("{p}:test:unit"), 1.0, &[])]).collect();
        let members: Vec<usize> = (0..tasks.len()).collect();

        // When named
        let name = name(&tasks, &members);

        // Then the name states the commands and the first packages and counts the rest
        assert_eq!(name, "lint, test:unit · a, b, c +2");
    }

    #[test]
    fn given_classes_of_unequal_work_when_the_cap_is_shared_then_each_keeps_a_runner_and_the_heavy_one_gets_the_rest() {
        let k = share_cap(&[900.0, 100.0, 50.0], 10);
        assert_eq!(k.iter().sum::<usize>(), 10);
        assert!(k.iter().all(|n| *n >= 1));
        assert!(k[0] > k[1] && k[1] >= k[2]);
    }

    #[test]
    fn given_a_jobs_tasks_when_a_spec_is_made_then_each_target_runs_once_over_exactly_its_projects_on_the_class_runner() {
        let tasks = vec![task("b:lint", 1.0, &[]), task("a:lint", 1.0, &[]), task("a:test:unit", 1.0, &[])];
        let templates: Value = serde_json::from_str(TEMPLATES).unwrap();
        let spec = job_spec("node", 0, "lint, test:unit · a, b", &tasks, &[0, 1, 2], &templates);
        assert_eq!(spec["id"], json!("node-1"));
        assert_eq!(spec["name"], json!("lint, test:unit · a, b"));
        assert_eq!(spec["runs_on"], json!("ubuntu-24.04"));
        let runs: Vec<&str> = spec["steps"].as_array().unwrap().iter().filter_map(|s| s["run"].as_str()).collect();
        assert_eq!(runs, vec!["pnpm exec nx run-many -t lint -p a,b", "pnpm exec nx run-many -t test:unit -p a"]);
    }
}
