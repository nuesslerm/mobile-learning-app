//! `wf ci plan setup`: the one call of the generated workflow's `setup` job after `wf` is built and the workspace installed. It reads the Nx graph, finds the
//! projects the push affects (`nx show projects --affected`; a dispatch, a missing base or `[ci:all]` means all), decides per lane from the lanes' tags whether any of
//! its projects is affected, plans the tests once and sizes each runtime lane's shards from the plan. Outputs: `affected`, `<lane>` (true/false), `<lane>_count` and `<lane>_matrix` (dashes as underscores).
use super::ci_lanes::Lane;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["base", "head", "message", "graph-file", "plan-file", "pin-weights", "weights-from"], flags: &["github-output"], positional: Positional::None, ..Spec::NONE };
const NX: &str = "node_modules/.bin/nx";
const NX_DEADLINE: Duration = Duration::from_secs(600);
const ZERO_SHA: &str = "0000000000000000000000000000000000000000";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LanePlanScope {
    Hosted,
    Local,
}

type LaneProjects = BTreeMap<String, (Lane, BTreeSet<String>)>;

/// The push is planned as a whole when there is no base to diff against, the base is not in the clone, or the message says `[ci:all]`.
pub fn plans_all(base: &str, message: &str, base_in_clone: impl Fn(&str) -> bool) -> bool {
    message.contains("[ci:all]") || base.is_empty() || base == ZERO_SHA || !base_in_clone(base)
}

/// The projects each lane runs tasks of: a project is in every lane some target of it is tagged with (its own `on:`/`run:` tags joined to the target's).
fn lane_projects(graph: &Value, scope: LanePlanScope) -> LaneProjects {
    let mut out = LaneProjects::new();
    let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    for (project, node) in graph["graph"]["nodes"].as_object().into_iter().flatten() {
        let own = strings(&node["data"]["tags"]);
        for target in node["data"]["targets"].as_object().into_iter().flatten().map(|(_, t)| t) {
            let tags = own.iter().cloned().chain(strings(&target["metadata"]["tags"])).collect::<Vec<_>>();
            if let Some(lane) = Lane::from_tags(tags.iter().map(String::as_str)).filter(|lane| scope == LanePlanScope::Local || !lane.manual_only()) {
                out.entry(lane.name().clone()).or_insert_with(|| (lane, BTreeSet::new())).1.insert(project.clone());
            }
        }
    }
    out
}

fn planned_task(test: &Value, roots: &BTreeMap<&str, &str>) -> Option<String> {
    if let Some(krate) = test["crate"].as_str() {
        let target = test["target"].as_str().map(str::to_string).or_else(|| test["kind"].as_str().map(|kind| match kind {
            "deployment-verification" => "cargo-verify-deployed".to_string(),
            _ => format!("cargo-{kind}"),
        }))?;
        return Some(format!("crate-{krate}:{target}"));
    }
    if let Some(platform) = test["platform"].as_str() {
        return Some(format!("e2e-{}:e2e-{platform}", test["name"].as_str()?));
    }
    let project = roots.get(test["dir"].as_str()?)?;
    Some(format!("{project}:{}", test["script"].as_str()?))
}

pub(crate) fn pin_lanes(plan: &mut Value, graph: &Value, scope: LanePlanScope) -> Result<LaneProjects, String> {
    let nodes = graph["graph"]["nodes"].as_object().ok_or("the Nx graph has no projects")?;
    let roots = nodes.iter().filter_map(|(name, node)| Some((node["data"]["root"].as_str()?, name.as_str()))).collect();
    let stages = plan.as_object_mut().and_then(|plan| plan.remove("stages")).ok_or("the test plan has no test lists")?;
    let stages = stages.as_object().ok_or("the test plan's test lists must be an object")?;
    let mut tasks = BTreeMap::new();
    for (stage, tests) in stages {
        let tests = tests.as_array().ok_or_else(|| format!("{stage} is not a test list"))?;
        for test in tests {
            if scope == LanePlanScope::Hosted && test["kind"] == "deployment-verification" {
                continue;
            }
            let id = planned_task(test, &roots).ok_or_else(|| format!("cannot identify the Nx task for {test}"))?;
            let (project, target) = id.split_once(':').expect("planned task has a project and target");
            let targets = nodes.get(project).and_then(|node| node["data"]["targets"].as_object()).ok_or_else(|| format!("planned test {id} is missing from the Nx graph"))?;
            let config = targets.get(target).ok_or_else(|| format!("planned test {id} is missing from the Nx graph"))?;
            if config["metadata"]["job"] == "none" {
                let prefix = format!("{target}:");
                let mut parts = targets.keys().filter(|key| key.strip_prefix(&prefix).is_some_and(|suffix| suffix.rsplit(':').next().is_some_and(|n| n.parse::<u32>().is_ok()))).peekable();
                if parts.peek().is_none() {
                    return Err(format!("local aggregate {id} has no numbered CI targets in the Nx graph"));
                }
                for part in parts {
                    let mut slice = test.clone();
                    slice["script"] = json!(part);
                    tasks.entry(format!("{project}:{part}")).or_insert(slice);
                }
            } else {
                tasks.entry(id).or_insert_with(|| test.clone());
            }
        }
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
    let lanes = lane_projects(graph, scope);
    plan["lanes"] = json!(lanes.iter().map(|(name, (lane, _))| (name, &lane.tags)).collect::<BTreeMap<_, _>>());
    Ok(lanes)
}

const MAX_MATRIX_JOBS: usize = 256;

fn matrix(count: usize) -> String {
    json!({"include": (1..=count).map(|n| json!({"n": n, "of": count})).collect::<Vec<_>>()}).to_string()
}

/// The step outputs: `affected` (`all` or the project list), and per lane `<lane>` (does it have an affected project), and for a runtime lane its shard count and matrix. A lane with no affected
/// project gets no shard whatever the plan holds; `counts` is the plan's shards per runtime lane.
pub fn outputs(lanes: &BTreeMap<String, (Lane, BTreeSet<String>)>, affected: Option<&BTreeSet<String>>, counts: &BTreeMap<String, usize>) -> Result<Vec<(String, String)>, String> {
    let mut out = vec![("affected".to_string(), affected.map_or("all".to_string(), |a| a.iter().cloned().collect::<Vec<_>>().join(",")))];
    for (name, (lane, projects)) in lanes {
        let hit = affected.is_none_or(|a| projects.iter().any(|p| a.contains(p)));
        out.push((name.clone(), hit.to_string()));
        if super::ci_nx_layout::runtime(lane) {
            let key = name.replace('-', "_");
            let count = if hit {
                *counts.get(name).ok_or_else(|| format!("lane {name} has no computed shard count"))?
            } else {
                0
            };
            if count > MAX_MATRIX_JOBS {
                return Err(format!("lane {name} needs {count} jobs, above GitHub Actions' {MAX_MATRIX_JOBS}-job matrix limit"));
            }
            out.push((format!("{key}_count"), count.to_string()));
            out.push((format!("{key}_matrix"), matrix(count)));
        }
    }
    Ok(out)
}

fn fail(error: String) -> Option<i32> {
    println!("{}", json!({"schema": "ci-plan/1", "ok": false, "error": error, "next": "wf ci plan setup --base <sha> --head <sha> --github-output"}));
    Some(1)
}

fn capture(cmd: &mut std::process::Command) -> Result<String, String> {
    let out = waits::output(cmd, NX_DEADLINE).map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("{}: {}", out.status, String::from_utf8_lossy(&out.stderr)))
    }
}

pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let (base, head, message) = (p.val("base").unwrap_or_default(), p.val("head").unwrap_or("HEAD"), p.val("message").unwrap_or_default());
    let graph_text = match capture(std::process::Command::new(NX).args(["graph", "--print"]).env("NX_DAEMON", "false")) {
        Ok(t) => t,
        Err(e) => return fail(format!("nx graph --print: {e}")),
    };
    let graph: Value = match serde_json::from_str(&graph_text) {
        Ok(g) => g,
        Err(e) => return fail(format!("the Nx graph does not parse: {e}")),
    };
    if let Some(file) = p.val("graph-file") {
        if let Err(e) = std::fs::write(file, &graph_text) {
            return fail(format!("{file}: {e}"));
        }
    }
    let all = plans_all(base, message, |b| std::process::Command::new("git").args(["cat-file", "-e", &format!("{b}^{{commit}}")]).output().is_ok_and(|o| o.status.success()));
    let affected: Option<BTreeSet<String>> = if all {
        None
    } else {
        match capture(std::process::Command::new(NX).args(["show", "projects", "--affected", "--json", &format!("--base={base}"), &format!("--head={head}")]).env("NX_DAEMON", "false")) {
            Ok(t) => match serde_json::from_str::<Vec<String>>(&t) {
                Ok(v) => Some(v.into_iter().collect()),
                Err(e) => return fail(format!("nx show projects does not parse: {e}")),
            },
            Err(e) => return fail(format!("nx show projects --affected: {e}")),
        }
    };
    // the plan of the tests is made by the verb that owns it, with the graph this call just read
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return fail(e.to_string()),
    };
    let sha = std::env::var("GITHUB_SHA").unwrap_or_else(|_| head.to_string());
    let mut plan_cmd = std::process::Command::new(exe);
    plan_cmd.args(["ci", "plan", "tests", if all { "--all" } else { "--changed" }, "--base", "last-green", "--sha", &sha, "--json"]);
    if let Some(file) = p.val("graph-file") {
        plan_cmd.env("WF_NX_GRAPH_FILE", file);
    }
    let plan_text = match capture(&mut plan_cmd) {
        Ok(t) => t,
        Err(e) => return fail(format!("wf ci plan tests: {e}")),
    };
    let mut plan: Value = match serde_json::from_str(&plan_text) {
        Ok(v) => v,
        Err(e) => return fail(format!("the test plan does not parse: {e}")),
    };
    let lanes = match pin_lanes(&mut plan, &graph, LanePlanScope::Hosted) {
        Ok(lanes) => lanes,
        Err(e) => return fail(e),
    };
    let runtime = || lanes.iter().filter(|(_, (lane, _))| super::ci_nx_layout::runtime(lane));
    let weights = match (p.val("pin-weights"), p.val("weights-from")) {
        (Some(_), Some(secret)) => super::shard_weights::measure_pg(secret).and_then(|measured| super::shard_weights::graph_weights(&measured.seconds, runtime().map(|(name, _)| name.as_str()))),
        (None, None) => super::test_plan::read_pinned_weights(),
        _ => return fail("--pin-weights and --weights-from must be passed together".into()),
    };
    let weights = match weights {
        Ok(weights) => weights,
        Err(e) => return fail(e),
    };
    let mut counts = BTreeMap::new();
    let mut shards = BTreeMap::new();
    for (name, (lane, _)) in runtime() {
        let entries = super::test_plan::lane_entries(&plan, name);
        let single_device = lane.has("android");
        let deal = super::test_plan::Weights::checked_lane(&weights, name).and_then(|weights| {
            super::test_plan::deal_lane(name, &entries, &weights, super::test_plan::SHARD_TARGET_S, false, single_device)
        });
        let deal = match deal {
            Ok(deal) => deal,
            Err(e) => return fail(e),
        };
        super::test_plan::warn_lane(name, &deal, single_device);
        counts.insert(name.clone(), deal.units.len());
        shards.insert(name.clone(), deal);
    }
    let out = match outputs(&lanes, affected.as_ref(), &counts) {
        Ok(out) => out,
        Err(e) => return fail(e),
    };
    if let Some(path) = p.val("pin-weights") {
        if let Err(e) = std::fs::write(path, weights.to_string()) {
            return fail(format!("{path}: {e}"));
        }
    }
    plan["shards"] = Value::Object(shards.iter().map(|(lane, deal)| {
        let scheduled = !deal.units.is_empty() && out.iter().any(|(key, value)| key == lane && value == "true");
        (lane.clone(), json!({"units": deal.units, "oversized": deal.oversized, "unmeasured": deal.unmeasured, "scheduled": scheduled}))
    }).collect());
    if let Some(run) = std::env::var("GITHUB_RUN_ID").ok().filter(|run| !run.is_empty()) {
        plan["run"] = json!(run);
    }
    if let Some(file) = p.val("plan-file") {
        if let Err(e) = std::fs::write(file, plan.to_string()) {
            return fail(format!("{file}: {e}"));
        }
    }
    if let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let lines: String = shards.iter().map(|(lane, deal)| format!("{}\n", json!({"lane": lane, "count": deal.units.len(), "target_s": super::test_plan::SHARD_TARGET_S, "oversized": deal.oversized, "unmeasured": deal.unmeasured}))).collect();
        let _ = std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| std::io::Write::write_all(&mut f, format!("### Lane shards\n```json\n{lines}```\n").as_bytes()));
    }
    if p.flag("github-output") {
        if let Err(e) = super::ci_plan::github_output(&out) {
            return fail(e);
        }
    }
    println!("{}", json!({"schema": "ci-plan/1", "ok": true, "all": all, "outputs": out.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<_, _>>()}));
    Some(0)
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
    fn given_a_graph_with_tagged_targets_when_the_lanes_are_read_then_each_lane_holds_the_projects_of_its_tagged_targets() {
        // Given a graph where one crate has checks and flow targets and an untagged target exists
        // When the lanes' projects are read
        let lanes = lane_projects(&graph(), LanePlanScope::Hosted);
        // Then a project sits in every lane it has a target for, a project tag joins the target's, and untagged targets add nothing
        assert_eq!(lanes.keys().map(String::as_str).collect::<Vec<_>>(), ["browser", "macos", "node-checks", "rust-checks", "rust-flow"]);
        assert_eq!(lanes["rust-flow"].1, BTreeSet::from(["crate-a".to_string()]));
    }

    #[test]
    fn given_a_retagged_task_when_the_plan_is_pinned_then_it_moves_once_to_the_graph_lane() {
        use super::super::test_plan::{deal_lane, lane_entries, SHARD_TARGET_S, Weights};
        // Given a selected flow test, a duplicate planner entry and a target retagged into checks
        let mut graph = graph();
        graph["graph"]["nodes"]["crate-a"]["data"]["targets"]["cargo-flow"]["metadata"]["tags"] = json!(["on:rust", "run:checks"]);
        let entry = json!({"kind": "flow", "crate": "a"});
        let mut plan = json!({"stages": {"flow-tests": [entry, entry]}});
        // When setup pins the plan and counts its shards
        pin_lanes(&mut plan, &graph, LanePlanScope::Hosted).unwrap();
        let checks = lane_entries(&plan, "rust-checks");
        let weights = Weights { units: BTreeMap::from([("crate-a".into(), 5)]), default: SHARD_TARGET_S };
        // Then the old lane is empty and the new lane owns one identified task and weighted unit
        assert!(lane_entries(&plan, "rust-flow").is_empty());
        assert!(plan.get("stages").is_none());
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
        let mut plan = json!({"stages": {"flow-tests": [{"kind": "flow", "crate": "a"}]}});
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
        for (project, target) in [("crate-a", "cargo-verify-deployed"), ("pkg", "test:verify:deployed")] {
            graph["graph"]["nodes"][project]["data"]["targets"][target] = json!({"metadata": {"tags": ["run:deployment-verification"]}});
        }
        let mut local = json!({"stages": {"deployment-verification-tests": [
            {"kind": "deployment-verification", "crate": "a"},
            {"kind": "deployment-verification", "package": "pkg", "dir": "frontend/pkg", "script": "test:verify:deployed"}
        ]}});
        let mut hosted = local.clone();
        // When each planner pins the graph, then only the local plan includes both exact tasks
        pin_lanes(&mut hosted, &graph, LanePlanScope::Hosted).unwrap();
        pin_lanes(&mut local, &graph, LanePlanScope::Local).unwrap();
        assert!(hosted["lanes"].get("deployment-verification").is_none());
        assert_eq!(hosted["tests"], json!([]));
        assert_eq!(local["lanes"]["deployment-verification"], json!(["run:deployment-verification"]));
        let tasks = super::super::test_plan::lane_entries(&local, "deployment-verification");
        assert_eq!(tasks.iter().map(|test| test["nxTask"].as_str().unwrap()).collect::<Vec<_>>(), [
            "crate-a:cargo-verify-deployed", "pkg:test:verify:deployed"
        ]);
    }

    #[test]
    fn given_a_local_aggregate_target_when_the_ci_plan_is_pinned_then_its_numbered_slices_are_selected() {
        // Given a local aggregate excluded by Nx and two numbered CI targets with their own tags
        let mut graph = graph();
        graph["graph"]["nodes"]["pkg"]["data"]["root"] = json!("frontend/pkg");
        graph["graph"]["nodes"]["pkg"]["data"]["targets"]["test:flow"] = json!({"metadata": {"job": "none"}});
        for slice in ["test:flow:orca:1", "test:flow:orca:2"] {
            graph["graph"]["nodes"]["pkg"]["data"]["targets"][slice] = json!({"metadata": {"tags": ["run:flow"]}});
        }
        let mut plan = json!({"stages": {"flow-tests": [{"kind": "flow", "package": "pkg", "dir": "frontend/pkg", "script": "test:flow"}]}});
        // When the CI plan is pinned, then each slice gets its own Nx task and weight key
        pin_lanes(&mut plan, &graph, LanePlanScope::Hosted).unwrap();
        let tasks = super::super::test_plan::lane_entries(&plan, "node-flow");
        assert_eq!(tasks.iter().map(|test| test["nxTask"].as_str().unwrap()).collect::<Vec<_>>(), ["pkg:test:flow:orca:1", "pkg:test:flow:orca:2"]);
        assert_eq!(tasks.iter().map(|test| test["unit"].as_str().unwrap()).collect::<Vec<_>>(), ["pkg/test:flow:orca:1", "pkg/test:flow:orca:2"]);
    }

    #[test]
    fn given_an_affected_set_when_the_outputs_are_made_then_a_lane_runs_only_with_an_affected_project_and_a_lane_without_one_has_count_zero() {
        // Given only the package affected, and a plan that wants 3 shards of node-checks and 2 of rust-flow
        let lanes = lane_projects(&graph(), LanePlanScope::Hosted);
        let counts = BTreeMap::from([("node-checks".to_string(), 3), ("rust-flow".to_string(), 2), ("browser".to_string(), 1)]);
        let out = outputs(&lanes, Some(&BTreeSet::from(["pkg".to_string()])), &counts).unwrap();
        // Then node-checks runs with three shards, rust-flow has none, and the matrix of an idle lane is empty
        assert_eq!((get(&out, "affected"), get(&out, "node-checks"), get(&out, "node_checks_count")), (Some("pkg"), Some("true"), Some("3")));
        assert_eq!((get(&out, "rust-flow"), get(&out, "rust_flow_count"), get(&out, "rust_flow_matrix")), (Some("false"), Some("0"), Some(r#"{"include":[]}"#)));
        assert_eq!(get(&out, "node_checks_matrix"), Some(r#"{"include":[{"n":1,"of":3},{"n":2,"of":3},{"n":3,"of":3}]}"#));
        // And the delegated macos lane reports affected only, with no shards
        assert_eq!((get(&out, "macos"), get(&out, "macos_count")), (Some("false"), None));
    }

    #[test]
    fn given_a_lane_near_the_matrix_limit_when_outputs_are_made_then_only_supported_counts_are_emitted() {
        // Given a runtime lane at the GitHub Actions matrix limit
        let all_lanes = lane_projects(&graph(), LanePlanScope::Hosted);
        let lanes = BTreeMap::from([("rust-flow".to_string(), all_lanes["rust-flow"].clone())]);
        let counts = |count| BTreeMap::from([("rust-flow".to_string(), count)]);
        // When the lane matrix is emitted
        let out = outputs(&lanes, None, &counts(256)).unwrap();
        let matrix: Value = serde_json::from_str(get(&out, "rust_flow_matrix").unwrap()).unwrap();
        // Then all 256 shards are present and a larger matrix fails planning
        assert_eq!(matrix["include"].as_array().unwrap().len(), 256);
        assert_eq!(matrix["include"][255], json!({"n": 256, "of": 256}));
        assert_eq!(outputs(&lanes, None, &counts(257)).unwrap_err(), "lane rust-flow needs 257 jobs, above GitHub Actions' 256-job matrix limit");
        assert_eq!(outputs(&lanes, None, &BTreeMap::new()).unwrap_err(), "lane rust-flow has no computed shard count");
    }

    #[test]
    fn given_ci_all_or_no_usable_base_when_planned_then_everything_is_affected_and_every_lane_runs() {
        // Given a message with [ci:all], a missing base, the zero base, a base the clone lacks, and a good base
        let has = |b: &str| b == "good";
        // When asked whether the push is planned as a whole
        // Then all but the good base without the marker say yes
        assert!(plans_all("good", "x [ci:all]", has) && plans_all("", "", has) && plans_all(ZERO_SHA, "", has) && plans_all("gone", "", has));
        assert!(!plans_all("good", "x", has));
        // And with no affected set every lane is a hit
        let counts = BTreeMap::from([("rust-checks".to_string(), 4), ("rust-flow".to_string(), 0), ("node-checks".to_string(), 0), ("browser".to_string(), 0)]);
        let out = outputs(&lane_projects(&graph(), LanePlanScope::Hosted), None, &counts).unwrap();
        assert_eq!((get(&out, "affected"), get(&out, "rust-checks"), get(&out, "rust_checks_count"), get(&out, "browser")), (Some("all"), Some("true"), Some("4"), Some("true")));
    }
}
