//! `wf ci plan setup`: the one call of the generated workflow's `setup` job after `wf` is built and the workspace installed. It asks the build engine which targets
//! passed before with the same inputs, leaves those out of the plan of every test, and sizes each runtime lane's shards from what is left.
//! Outputs: `<lane>` (does it have a test to run), and for a runtime lane `<lane>_count` and `<lane>_matrix` (dashes as underscores).
use super::ci_lanes::Lane;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};
use wf_run::{Engine, Graph, Saved};

const SPEC: Spec = Spec { values: &["sha", "graph-file", "plan-file", "pin-weights", "weights-from"], flags: &["github-output"], positional: Positional::None, ..Spec::NONE };
const PLAN_DEADLINE: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LanePlanScope {
    Hosted,
    Local,
}

/// The lanes some target is tagged for, by name.
type Lanes = BTreeMap<String, Lane>;

/// Every lane some target is tagged for: a project's own `on:`/`run:` tags join its targets'.
pub(crate) fn lanes_of(graph: &Value, scope: LanePlanScope) -> Lanes {
    let mut out = Lanes::new();
    let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    for (_, node) in graph["graph"]["nodes"].as_object().into_iter().flatten() {
        let own = strings(&node["data"]["tags"]);
        for target in node["data"]["targets"].as_object().into_iter().flatten().map(|(_, t)| t) {
            let tags = own.iter().cloned().chain(strings(&target["metadata"]["tags"])).collect::<Vec<_>>();
            if let Some(lane) = Lane::from_tags(tags.iter().map(String::as_str)).filter(|lane| scope == LanePlanScope::Local || !lane.manual_only()) {
                out.entry(lane.name().clone()).or_insert(lane);
            }
        }
    }
    out
}

fn planned_task(test: &Value, roots: &BTreeMap<&str, &str>) -> Option<String> {
    if test["kind"] == "deployment-verification" {
        return Some(format!("{}:{}", test["project"].as_str()?, test["target"].as_str()?));
    }
    if let Some(krate) = test["crate"].as_str() {
        let target = test["target"].as_str().map(str::to_string).or_else(|| test["kind"].as_str().map(|kind| format!("cargo-{kind}")))?;
        return Some(format!("crate-{krate}:{target}"));
    }
    if let Some(platform) = test["platform"].as_str() {
        return Some(format!("e2e-{}:e2e-{platform}", test["name"].as_str()?));
    }
    let project = roots.get(test["dir"].as_str()?)?;
    Some(format!("{project}:{}", test["script"].as_str()?))
}

pub(crate) fn pin_lanes(plan: &mut Value, graph: &Value, scope: LanePlanScope) -> Result<Lanes, String> {
    let nodes = graph["graph"]["nodes"].as_object().ok_or("the Nx graph has no projects")?;
    let roots = nodes.iter().filter_map(|(name, node)| Some((node["data"]["root"].as_str()?, name.as_str()))).collect();
    let selected = plan.as_object_mut().and_then(|plan| plan.remove("tasks")).ok_or("the test plan has no tasks")?;
    let Value::Array(selected) = selected else { return Err("the test plan's tasks must be an array".into()) };
    let mut tasks = BTreeMap::new();
    for test in selected {
        if scope == LanePlanScope::Hosted && test["kind"] == "deployment-verification" {
            continue;
        }
        let id = planned_task(&test, &roots).ok_or_else(|| format!("cannot identify the Nx task for {test}"))?;
        let (project, target) = id.split_once(':').expect("planned task has a project and target");
        nodes.get(project).and_then(|node| node["data"]["targets"].get(target)).ok_or_else(|| format!("planned test {id} is missing from the Nx graph"))?;
        tasks.entry(id).or_insert(test);
    }
    let assigned = super::ci_lanes::read(graph, &tasks.keys().cloned().collect::<Vec<_>>())?;
    let mut tests = Vec::with_capacity(tasks.len());
    for (id, mut test) in tasks {
        let lane = assigned.get(&id).ok_or_else(|| format!("planned test {id} has no lane"))?;
        if lane.manual_only() != (test["kind"] == "deployment-verification") {
            return Err(format!("planned test {id} must use a manual lane exactly when it verifies a deployment"));
        }
        let unit = super::ci_nx_layout::unit_of_task(lane, &id).ok_or_else(|| format!("planned test {id} has no shard unit"))?;
        test["nxTask"] = json!(id);
        test["lane"] = json!(lane.name());
        test["unit"] = json!(unit);
        tests.push(test);
    }
    plan["tests"] = json!(tests);
    let lanes = lanes_of(graph, scope);
    plan["lanes"] = json!(lanes.iter().map(|(name, lane)| (name, &lane.tags)).collect::<BTreeMap<_, _>>());
    Ok(lanes)
}

/// Leaves in the plan the tests without an earlier pass of the same inputs, each with its hash and why it runs. The others stay by id, as `saved`.
fn leave_out_saved(plan: &mut Value, graph: &Graph, saved: &Saved, fresh: impl Fn(&str) -> bool) -> Result<(), String> {
    let hashes: BTreeMap<&str, &str> = graph.targets.iter().map(|target| (target.id.as_str(), target.hash.as_str())).collect();
    let Value::Array(tests) = plan["tests"].take() else { return Err("the test plan has no tests".into()) };
    let (mut run, mut passed) = (Vec::new(), Vec::new());
    for mut test in tests {
        let id = test["nxTask"].as_str().ok_or("a planned test has no target")?.to_string();
        let hash = *hashes.get(id.as_str()).filter(|hash| !hash.is_empty()).ok_or_else(|| format!("no pass of {id} can be saved: its target must be cached and name what it reads"))?;
        let why = match saved {
            _ if test["platform"].as_str().is_some_and(&fresh) => "the commit asks for a fresh run",
            Saved::Off(why) => why,
            Saved::Known(ids) if ids.contains(&id) => {
                passed.push(id);
                continue;
            }
            Saved::Known(_) => "no saved pass of these inputs",
        };
        test["hash"] = json!(hash);
        test["why"] = json!([why]);
        run.push(test);
    }
    plan["tests"] = json!(run);
    plan["saved"] = json!(passed);
    Ok(())
}

const MAX_MATRIX_JOBS: usize = 256;

fn matrix(count: usize) -> String {
    json!({"include": (1..=count).map(|n| json!({"n": n, "of": count})).collect::<Vec<_>>()}).to_string()
}

/// The step outputs: per lane whether the plan has a test for it, and for a runtime lane its shard count and matrix. `counts` is the shards per runtime lane.
fn outputs(lanes: &Lanes, plan: &Value, counts: &BTreeMap<String, usize>) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (name, lane) in lanes {
        let hit = plan["tests"].as_array().into_iter().flatten().any(|test| test["lane"] == name.as_str());
        out.push((name.clone(), hit.to_string()));
        if super::ci_nx_layout::runtime(lane) {
            let key = name.replace('-', "_");
            let count = *counts.get(name).ok_or_else(|| format!("lane {name} has no computed shard count"))?;
            if count > MAX_MATRIX_JOBS {
                return Err(format!("lane {name} needs {count} jobs, above GitHub Actions' {MAX_MATRIX_JOBS}-job matrix limit"));
            }
            out.push((format!("{key}_count"), count.to_string()));
            out.push((format!("{key}_matrix"), matrix(count)));
        }
    }
    Ok(out)
}

/// The project graph as printed, for the lanes, and the engine's targets with their hashes.
fn read_graphs(root: &Path, engine: &(impl Engine + Sync)) -> Result<(String, Graph), String> {
    std::thread::scope(|scope| {
        let targets = scope.spawn(|| engine.targets());
        let printed = super::nx::project_graph_output(root)?;
        Ok((printed, targets.join().map_err(|_| "listing the targets crashed")??))
    })
}

/// Every test CI knows, planned by the verb that owns the list, with the graph this call just read.
fn every_test(sha: &str, graph_file: Option<&str>) -> Result<Value, String> {
    let mut command = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command.args(["ci", "plan", "tests", "--all", "--sha", sha, "--json"]);
    if let Some(file) = graph_file {
        command.env("WF_NX_GRAPH_FILE", file);
    }
    let out = waits::output(&mut command, PLAN_DEADLINE).map_err(|e| format!("wf ci plan tests: {e}"))?;
    if !out.status.success() {
        return Err(format!("wf ci plan tests: {}: {}{}", out.status, String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("the test plan does not parse: {e}"))
}

fn weights_of(p: &Parsed, graph: &Value, lanes: &Lanes) -> Result<Value, String> {
    let runtime = lanes.iter().filter(|(_, lane)| super::ci_nx_layout::runtime(lane)).map(|(name, _)| name.as_str());
    match (p.val("pin-weights"), p.val("weights-from")) {
        (Some(path), Some(secret)) => {
            let weights = super::shard_weights::graph_weights(&super::shard_weights::measure_from(secret, graph)?.seconds, runtime)?;
            write(path, &weights.to_string())?;
            Ok(weights)
        }
        (None, None) => super::test_plan::read_pinned_weights(),
        _ => Err("--pin-weights and --weights-from must be passed together".into()),
    }
}

type Deals = BTreeMap<String, super::test_plan::LaneDeal>;

fn deal_lanes(plan: &Value, lanes: &Lanes, weights: &Value) -> Result<Deals, String> {
    use super::test_plan::{deal_lane, lane_entries, warn_lane, Weights, SHARD_TARGET_S};
    let mut deals = Deals::new();
    for (name, lane) in lanes.iter().filter(|(_, lane)| super::ci_nx_layout::runtime(lane)) {
        let single_device = lane.has("android");
        let deal = deal_lane(name, &lane_entries(plan, name), &Weights::checked_lane(weights, name)?, SHARD_TARGET_S, false, single_device)?;
        warn_lane(name, &deal, single_device);
        deals.insert(name.clone(), deal);
    }
    Ok(deals)
}

fn write(path: &str, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))
}

fn summarize(plan: &Value, deals: &Deals) {
    let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") else { return };
    let size = |key: &str| plan[key].as_array().map_or(0, Vec::len);
    let lines: String = deals.iter().map(|(lane, deal)| format!("{}\n", json!({"lane": lane, "count": deal.units.len(), "target_s": super::test_plan::SHARD_TARGET_S, "oversized": deal.oversized, "unmeasured": deal.unmeasured}))).collect();
    let text = format!("### The plan\n{} targets to run, {} already passed with the same inputs\n```json\n{lines}```\n", size("tests"), size("saved"));
    let written = std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
    if let Err(why) = written {
        wf_kit::wf_err!("wf: the plan is missing from the step summary: {why}");
    }
}

fn setup(p: &Parsed) -> Result<Value, String> {
    let root = super::e2e_tests::repo();
    let sha = p.val("sha").map_or_else(super::e2e_tests::head_sha, str::to_string);
    let engine = wf_run::open(&root, 1);
    let (printed, targets) = read_graphs(&root, &engine)?;
    let graph: Value = serde_json::from_str(&printed).map_err(|e| format!("the Nx graph does not parse: {e}"))?;
    if let Some(file) = p.val("graph-file") {
        write(file, &printed)?;
    }
    let mut plan = every_test(&sha, p.val("graph-file"))?;
    let lanes = pin_lanes(&mut plan, &graph, LanePlanScope::Hosted)?;
    let planned: BTreeSet<&str> = plan["tests"].as_array().into_iter().flatten().filter_map(|test| test["nxTask"].as_str()).collect();
    let saved = engine.passed(&targets.targets.iter().filter(|target| planned.contains(target.id.as_str())).collect::<Vec<_>>())?;
    leave_out_saved(&mut plan, &targets, &saved, |platform| super::test_plan::fresh_asked(platform, &sha))?;
    let deals = deal_lanes(&plan, &lanes, &weights_of(p, &graph, &lanes)?)?;
    let out = outputs(&lanes, &plan, &deals.iter().map(|(lane, deal)| (lane.clone(), deal.units.len())).collect())?;
    plan["shards"] = deals.iter().map(|(lane, deal)| (lane.clone(), json!({"units": deal.units, "oversized": deal.oversized, "unmeasured": deal.unmeasured, "scheduled": !deal.units.is_empty()}))).collect();
    if let Some(run) = std::env::var("GITHUB_RUN_ID").ok().filter(|run| !run.is_empty()) {
        plan["run"] = json!(run);
    }
    if let Some(file) = p.val("plan-file") {
        write(file, &plan.to_string())?;
    }
    summarize(&plan, &deals);
    if p.flag("github-output") {
        super::ci_plan::github_output(&out)?;
    }
    Ok(json!({"schema": "ci-plan/1", "ok": true, "run": plan["tests"].as_array().map(Vec::len), "saved": plan["saved"].as_array().map(Vec::len), "outputs": out.into_iter().map(|(key, value)| (key, json!(value))).collect::<serde_json::Map<_, _>>()}))
}

pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let (answer, code) = match setup(&p) {
        Ok(answer) => (answer, 0),
        Err(error) => (json!({"schema": "ci-plan/1", "ok": false, "error": error, "next": "wf ci plan setup --sha <sha> --github-output"}), 1),
    };
    println!("{answer}");
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Value {
        json!({"graph": {"nodes": {
            "crate-a": {"data": {"tags": ["rust"], "targets": {"cargo-unit": {"metadata": {"tags": ["on:rust", "run:checks"]}}, "cargo-flow": {"metadata": {"tags": ["on:rust", "run:flow"]}}}}},
            "pkg": {"data": {"tags": ["on:node"], "targets": {"lint": {"metadata": {"tags": ["run:checks"]}}}}},
            "e2e-x": {"data": {"targets": {"e2e-browser": {"metadata": {"tags": ["on:browser"]}}, "build": {}}}},
            "e2e-m": {"data": {"targets": {"e2e-ios": {"metadata": {"tags": ["on:macos"]}}}}},
        }}})
    }

    fn get<'a>(out: &'a [(String, String)], key: &str) -> Option<&'a str> {
        out.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    #[test]
    fn given_a_graph_with_tagged_targets_when_the_lanes_are_read_then_each_tagged_target_s_lane_is_there() {
        // Given a graph where one crate has checks and flow targets and an untagged target exists
        // When the lanes are read
        let lanes = lanes_of(&graph(), LanePlanScope::Hosted);
        // Then every tagged target's lane is there, a project tag joins the target's, and untagged targets add nothing
        assert_eq!(lanes.keys().map(String::as_str).collect::<Vec<_>>(), ["browser", "macos", "node-checks", "rust-checks", "rust-flow"]);
    }

    #[test]
    fn given_a_retagged_task_when_the_plan_is_pinned_then_it_moves_once_to_the_graph_lane() {
        use super::super::test_plan::{deal_lane, lane_entries, SHARD_TARGET_S, Weights};
        // Given a selected flow test, a duplicate planner entry and a target retagged into checks
        let mut graph = graph();
        graph["graph"]["nodes"]["crate-a"]["data"]["targets"]["cargo-flow"]["metadata"]["tags"] = json!(["on:rust", "run:checks"]);
        let entry = json!({"kind": "flow", "crate": "a"});
        let mut plan = json!({"tasks": [entry, entry]});
        // When setup pins the plan and counts its shards
        pin_lanes(&mut plan, &graph, LanePlanScope::Hosted).unwrap();
        let checks = lane_entries(&plan, "rust-checks");
        let weights = Weights { units: BTreeMap::from([("crate-a".into(), 5)]), default: SHARD_TARGET_S };
        // Then the old lane is empty and the new lane owns one identified task and weighted unit
        assert!(lane_entries(&plan, "rust-flow").is_empty());
        assert!(plan.get("tasks").is_none() && plan.get("stages").is_none());
        assert_eq!(plan["tests"].as_array().unwrap().len(), 1);
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0]["nxTask"], "crate-a:cargo-flow");
        assert_eq!(checks[0]["unit"], "crate-a");
        assert_eq!(deal_lane("rust-checks", &checks, &weights, SHARD_TARGET_S, true, false).unwrap().units.len(), 1);
    }

    #[test]
    fn given_a_selected_task_without_tags_when_pinned_then_setup_reports_the_exact_nx_id() {
        // Given a selected target present in Nx without inherited or target lane tags
        let mut graph = graph();
        graph["graph"]["nodes"]["crate-a"]["data"]["targets"]["cargo-flow"] = json!({});
        let mut plan = json!({"tasks": [{"kind": "flow", "crate": "a"}]});
        // When setup pins the plan, then it fails with the selected target id
        let error = pin_lanes(&mut plan, &graph, LanePlanScope::Hosted).unwrap_err();
        assert!(error.contains("carry no `on:`/`run:` tag") && error.contains("crate-a:cargo-flow"), "{error}");
    }

    #[test]
    fn given_deployment_targets_when_a_plan_is_pinned_then_only_the_local_plan_includes_them() {
        // Given a package and a crate with verification targets
        let mut graph = graph();
        graph["graph"]["nodes"]["pkg"]["data"]["root"] = json!("frontend/pkg");
        graph["graph"]["nodes"]["pkg"]["data"]["tags"] = json!([]);
        for (project, target) in [("crate-a", "cargo-build-deployment-probe-a"), ("pkg", "cargo-build-deployment-probe-b")] {
            graph["graph"]["nodes"][project]["data"]["targets"][target] = json!({"metadata": {"tags": ["run:deployment-verification"]}});
        }
        let mut local = json!({"tasks": [
            {"kind": "deployment-verification", "project": "crate-a", "target": "cargo-build-deployment-probe-a", "crate": "a"},
            {"kind": "deployment-verification", "project": "pkg", "target": "cargo-build-deployment-probe-b", "crate": "b"}
        ]});
        let mut hosted = local.clone();
        // When each planner pins the graph, then only the local plan includes both exact tasks
        pin_lanes(&mut hosted, &graph, LanePlanScope::Hosted).unwrap();
        pin_lanes(&mut local, &graph, LanePlanScope::Local).unwrap();
        assert!(hosted["lanes"].get("deployment-verification").is_none());
        assert_eq!(hosted["tests"], json!([]));
        assert_eq!(local["lanes"]["deployment-verification"], json!(["run:deployment-verification"]));
        let tasks = super::super::test_plan::lane_entries(&local, "deployment-verification");
        assert_eq!(tasks.iter().map(|test| test["nxTask"].as_str().unwrap()).collect::<Vec<_>>(), [
            "crate-a:cargo-build-deployment-probe-a", "pkg:cargo-build-deployment-probe-b"
        ]);
    }

    #[test]
    fn given_flow_modules_when_the_ci_plan_is_pinned_then_each_has_its_own_weight() {
        // Given two generated flow modules tagged for the same lane
        let mut graph = graph();
        graph["graph"]["nodes"]["pkg"]["data"]["root"] = json!("frontend/pkg");
        let modules = ["test:flow:app:shell:orca", "test:flow:lib:webview:orca"];
        let entries = modules.map(|target| {
            graph["graph"]["nodes"]["pkg"]["data"]["targets"][target] = json!({"metadata": {"tags": ["run:flow"]}});
            json!({"kind": "flow", "package": "pkg", "dir": "frontend/pkg", "script": target})
        });
        let mut plan = json!({"tasks": entries});
        // When the CI plan is pinned, then each module keeps its own Nx task and weight key
        pin_lanes(&mut plan, &graph, LanePlanScope::Hosted).unwrap();
        let tasks = super::super::test_plan::lane_entries(&plan, "node-flow");
        assert_eq!(tasks.iter().map(|test| test["nxTask"].as_str().unwrap()).collect::<Vec<_>>(), modules.map(|target| format!("pkg:{target}")));
        assert_eq!(tasks.iter().map(|test| test["unit"].as_str().unwrap()).collect::<Vec<_>>(), modules.map(|target| format!("pkg/{target}")));
    }

    fn target(id: &str, hash: &str) -> wf_run::Target {
        serde_json::from_value(json!({"id": id, "package": "", "dir": "", "kind": "test", "files": [], "hash": hash})).unwrap()
    }

    #[test]
    fn given_saved_passes_when_the_plan_is_cut_then_only_tests_without_one_stay_with_their_hash_and_reason() {
        // Given three planned tests, two of which passed before with the same inputs, one of those on Android
        let listed = Graph { files: vec![], targets: vec![target("a:flow", "1"), target("b:flow", "2"), target("e2e-x:e2e-android", "3")] };
        let planned = json!({"tests": [{"nxTask": "a:flow"}, {"nxTask": "b:flow"}, {"nxTask": "e2e-x:e2e-android", "platform": "android"}]});
        let cut = |saved: &Saved, fresh: bool| {
            let mut plan = planned.clone();
            leave_out_saved(&mut plan, &listed, saved, |_| fresh).unwrap();
            (plan["tests"].as_array().unwrap().iter().map(|t| format!("{} {} {}", t["nxTask"].as_str().unwrap(), t["hash"].as_str().unwrap(), t["why"][0].as_str().unwrap())).collect::<Vec<_>>(), plan["saved"].clone())
        };
        let known = Saved::Known(BTreeSet::from(["a:flow".to_string(), "e2e-x:e2e-android".to_string()]));
        // When the plan is cut, then the test without a pass stays
        assert_eq!(cut(&known, false), (vec!["b:flow 2 no saved pass of these inputs".to_string()], json!(["a:flow", "e2e-x:e2e-android"])));
        // And a commit that asks for a fresh device run keeps the Android test
        assert_eq!(cut(&known, true).0, ["b:flow 2 no saved pass of these inputs", "e2e-x:e2e-android 3 the commit asks for a fresh run"]);
        // And with the store switched off everything runs and says so
        assert_eq!(cut(&Saved::Off("r2 reached its spending stop".into()), false).0.len(), 3);
    }

    #[test]
    fn given_a_planned_test_the_engine_cannot_save_when_the_plan_is_cut_then_planning_fails_and_names_it() {
        // Given a planned test whose target is not among the cached ones
        let mut plan = json!({"tests": [{"nxTask": "a:check"}]});
        // When the plan is cut, then it is refused, since the test would run on every push
        let error = leave_out_saved(&mut plan, &Graph::default(), &Saved::Known(BTreeSet::new()), |_| false).unwrap_err();
        assert!(error.contains("a:check"), "{error}");
    }

    #[test]
    fn given_a_plan_when_the_outputs_are_made_then_a_lane_runs_only_with_a_test_and_a_lane_without_one_has_count_zero() {
        // Given a plan with tests for node-checks only, sized to three shards
        let lanes = lanes_of(&graph(), LanePlanScope::Hosted);
        let plan = json!({"tests": [{"lane": "node-checks"}]});
        let counts = ["browser", "node-checks", "rust-checks", "rust-flow"].map(|lane| (lane.to_string(), if lane == "node-checks" { 3 } else { 0 })).into();
        // When the outputs are made
        let out = outputs(&lanes, &plan, &counts).unwrap();
        // Then node-checks runs with three shards, and rust-flow has none and an empty matrix
        assert_eq!((get(&out, "node-checks"), get(&out, "node_checks_count")), (Some("true"), Some("3")));
        assert_eq!((get(&out, "rust-flow"), get(&out, "rust_flow_count"), get(&out, "rust_flow_matrix")), (Some("false"), Some("0"), Some(r#"{"include":[]}"#)));
        assert_eq!(get(&out, "node_checks_matrix"), Some(r#"{"include":[{"n":1,"of":3},{"n":2,"of":3},{"n":3,"of":3}]}"#));
        // And the delegated macos lane reports only that it has none
        assert_eq!((get(&out, "macos"), get(&out, "macos_count")), (Some("false"), None));
    }

    #[test]
    fn given_a_lane_near_the_matrix_limit_when_outputs_are_made_then_only_supported_counts_are_emitted() {
        // Given a runtime lane at the GitHub Actions matrix limit
        let all_lanes = lanes_of(&graph(), LanePlanScope::Hosted);
        let lanes = BTreeMap::from([("rust-flow".to_string(), all_lanes["rust-flow"].clone())]);
        let counts = |count| BTreeMap::from([("rust-flow".to_string(), count)]);
        let plan = json!({"tests": [{"lane": "rust-flow"}]});
        // When the lane matrix is emitted
        let out = outputs(&lanes, &plan, &counts(256)).unwrap();
        let matrix: Value = serde_json::from_str(get(&out, "rust_flow_matrix").unwrap()).unwrap();
        // Then all 256 shards are present and a larger matrix fails planning
        assert_eq!(matrix["include"].as_array().unwrap().len(), 256);
        assert_eq!(matrix["include"][255], json!({"n": 256, "of": 256}));
        assert_eq!(outputs(&lanes, &plan, &counts(257)).unwrap_err(), "lane rust-flow needs 257 jobs, above GitHub Actions' 256-job matrix limit");
        assert_eq!(outputs(&lanes, &plan, &BTreeMap::new()).unwrap_err(), "lane rust-flow has no computed shard count");
    }
}
