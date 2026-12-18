//! `wf ci plan shard-weights [--pin <path> [--from <SECRET>]] [--report [--run <id>] [--plan <path>] [--send]] [--db-file <path>]`: `--pin` writes the weights the database measures beside the run's `wf` binary so every shard of the run deals from one snapshot; the cost of each flow, typecheck, integration, cli-e2e,
//! browser and Android unit as the CI database measured it, in the format of `data/shard-weights.json`, so the shard split follows what the stages took and not a
//! guess. The measure is the shard runner's own span of the unit (`CI_UNIT`); a unit it has none for falls back to its Nx tasks (`CI_TASK`: the milliseconds of
//! every task that ran). A unit's cost in one run is that sum; its weight is the median over the runs, in seconds. `--report` sets the split of one run against
//! what the shards measured: the seconds each shard was predicted to carry and the seconds its units took.
use super::ci_lanes::{self, Lane};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use wf_bucket::ci_db::{self, UnitSpan, Working};

const STAGES: [&str; 6] = ["flow-tests", "typecheck-lint-unit-tests", "integration-tests", "cli-e2e-tests", "browser-e2e-tests", "android-e2e-tests"];
const FLOOR_S: u64 = 5;

/// A stage whose units the shards deal out by weight.
pub(crate) fn weighted(stage: &str) -> bool {
    STAGES.contains(&stage)
}

/// The stage a job belongs to: `flow-tests (3/6)` is `flow-tests`; a `core-tests` job runs two stages, told apart by the task's target.
fn stage_of(job: &str, task: &str) -> Option<&'static str> {
    let base = job.split(" (").next().unwrap_or(job);
    if base == "core-tests" {
        let target = crate::infrastructure::nx_ledger::target_of(task);
        return (target.starts_with("test:flow") || ["test:contract", "cargo-flow", "cargo-contract"].contains(&target)).then_some("flow-tests");
    }
    STAGES.into_iter().find(|s| *s == base)
}

/// Node flow projects whose tasks together exceed a shard, so each task deals as a unit of its own.
const SPLIT_FLOW_PROJECTS: &[&str] = &["@app/remote-chat-agent"];

/// The unit a task counts for, as `wf ci plan tests` names them, by the kind of its lane (`flow`, `integration`, `cli-e2e`, `e2e`, `checks`): a crate's replay group is `crate-<crate>/<group task>`,
/// a flow or e2e group `crate-<crate>/<group>`, everything else of a project is the project.
pub(crate) fn unit_of(label: &str, task: &str) -> Option<String> {
    let (project, target) = task.split_once(':')?;
    let kind = label;
    if kind == "integration" && project.starts_with("crate-") && target.starts_with("replay-") {
        return Some(format!("{project}/{target}"));
    }
    if kind == "integration" && project.starts_with("crate-") && target.starts_with("cargo-integration-") {
        return Some(format!("{project}/{}", &target["cargo-integration-".len()..]));
    }
    if kind == "flow" && project.starts_with("crate-") && target.starts_with("cargo-flow-") {
        return Some(format!("{project}/{}", &target["cargo-flow-".len()..]));
    }
    if kind == "flow" && project.starts_with("crate-") && target.starts_with("cargo-contract-") {
        return Some(format!("{project}/{}", &target["cargo-contract-".len()..]));
    }
    if kind == "flow" && (target.starts_with("test:flow:") || SPLIT_FLOW_PROJECTS.contains(&project)) {
        return Some(format!("{project}/{target}"));
    }
    if kind == "cli-e2e" && project.starts_with("crate-") && target.starts_with("cargo-e2e-") && target != "cargo-e2e-smoke" {
        return Some(format!("{project}/{}", &target["cargo-e2e-".len()..]));
    }
    if kind == "e2e" {
        // a browser or Android test is the Nx project `e2e-<name>` and the plan's unit is `<name>`
        return target.starts_with("e2e-").then(|| project.strip_prefix("e2e-").map(str::to_string)).flatten();
    }
    Some(project.to_string())
}

/// lane -> unit -> weight in seconds, from rows of `{RUN_ID, JOB, TASK, MS}` of tasks that ran.
pub fn costs(rows: &[Value], graph: Option<&Value>) -> BTreeMap<String, BTreeMap<String, u64>> {
    let mut sums: BTreeMap<(String, String), BTreeMap<String, u64>> = BTreeMap::new();
    let mut lanes: BTreeMap<&str, Option<Lane>> = BTreeMap::new();
    for row in rows {
        let (Some(job), Some(task), Some(run), Some(ms)) = (row["JOB"].as_str(), row["TASK"].as_str(), row["RUN_ID"].as_str(), row["MS"].as_u64()) else { continue };
        let current = lanes.entry(task).or_insert_with(|| graph.and_then(|doc| ci_lanes::task_lane(doc, task)));
        // only a read with no graph (a sealed file) names a lane by the old stage of its job; the setup's pin reads the current graph alone
        let legacy = (graph.is_none() && current.is_none()).then(|| stage_of(job, task).and_then(|stage| ci_lanes::of_stage(stage, task.starts_with("crate-")))).flatten();
        let Some(lane) = current.as_ref().or(legacy.as_ref()) else { continue };
        if !super::ci_nx_layout::runtime(lane) {
            continue;
        }
        let Some(unit) = unit_of(lane.kind(), task) else { continue };
        *sums.entry((lane.name(), unit)).or_default().entry(run.to_string()).or_default() += ms;
    }
    let mut out: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    for ((stage, unit), runs) in sums {
        let mut each: Vec<u64> = runs.into_values().collect();
        each.sort_unstable();
        let median = each[each.len() / 2];
        out.entry(stage).or_default().insert(unit, (median.div_ceil(1000)).max(FLOOR_S));
    }
    out
}

/// lane -> unit -> weight in seconds, from rows of `{RUN_ID, STAGE, UNIT, MS}` of the shard runner's own spans of units that ran.
pub fn costs_of_units(rows: &[Value]) -> BTreeMap<String, BTreeMap<String, u64>> {
    let mut sums: BTreeMap<(String, String), BTreeMap<String, u64>> = BTreeMap::new();
    for row in rows {
        let (Some(label), Some(unit), Some(run), Some(ms)) = (row["STAGE"].as_str(), row["UNIT"].as_str(), row["RUN_ID"].as_str(), row["MS"].as_u64()) else { continue };
        let Some(lane) = crate::infrastructure::ci_lanes::of_label(label, unit) else { continue };
        if ms > 0 && lane != "macos" {
            *sums.entry((lane, unit.to_string())).or_default().entry(run.to_string()).or_default() += ms;
        }
    }
    let mut out: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    for ((stage, unit), runs) in sums {
        let mut each: Vec<u64> = runs.into_values().collect();
        each.sort_unstable();
        out.entry(stage).or_default().insert(unit, each[each.len() / 2].div_ceil(1000).max(FLOOR_S));
    }
    out
}

/// The unit spans over the tasks: a unit the shard runner measured takes its span's weight, every other unit keeps the weight its Nx tasks give.
pub fn preferring_units(spans: BTreeMap<String, BTreeMap<String, u64>>, tasks: BTreeMap<String, BTreeMap<String, u64>>) -> BTreeMap<String, BTreeMap<String, u64>> {
    let mut out = tasks;
    for (stage, units) in spans {
        out.entry(stage).or_default().extend(units);
    }
    out
}

/// The weights file with the measured units replaced and the rest kept, units longest first.
/// What `measure` read: the seconds per stage and unit, and how many runs, unit rows and task rows they come from.
pub struct Measured {
    pub seconds: BTreeMap<String, BTreeMap<String, u64>>,
    pub runs: usize,
    pub unit_rows: usize,
    pub task_rows: usize,
}

/// The weights the CI database measures: per stage and unit, the median seconds over its runs (a unit's span, else its Nx tasks that ran), with the runs, unit rows and task rows read.
pub fn measure(db: &std::path::Path) -> Result<Measured, String> {
    let ran_tasks = ci_db::tasks_in(db, None, Some("ran")).map(|tasks| tasks.into_iter().map(|t| json!({"RUN_ID": t.run, "JOB": t.job, "TASK": t.task, "MS": t.ms})).collect::<Vec<Value>>())?;
    let units = ci_db::ran_unit_rows_at(db)?;
    let runs = ran_tasks.iter().chain(&units).filter_map(|r| r["RUN_ID"].as_str()).collect::<std::collections::BTreeSet<_>>().len();
    Ok(Measured { seconds: preferring_units(costs_of_units(&units), costs(&ran_tasks, None)), runs, unit_rows: units.len(), task_rows: ran_tasks.len() })
}

/// `measure` over the Postgres copy of the CI database (`wf ci db pg-load` keeps it current), whose URI is the secret `secret`.
pub fn measure_pg(secret: &str, graph: &Value) -> Result<Measured, String> {
    use wf_bucket::ci_pg::rows;
    let ran_tasks = rows(secret, "SELECT run_id AS \"RUN_ID\", job AS \"JOB\", task AS \"TASK\", ms AS \"MS\" FROM nx_tasks WHERE outcome = 'ran'")?;
    let units = rows(secret, "SELECT run_id AS \"RUN_ID\", stage AS \"STAGE\", unit AS \"UNIT\", ms AS \"MS\" FROM shard_units WHERE outcome = 'ran'")?;
    let runs = ran_tasks.iter().chain(&units).filter_map(|r| r["RUN_ID"].as_str()).collect::<std::collections::BTreeSet<_>>().len();
    Ok(Measured { seconds: preferring_units(costs_of_units(&units), costs(&ran_tasks, Some(graph))), runs, unit_rows: units.len(), task_rows: ran_tasks.len() })
}

/// The weights a run deals from, measured from the CI database: per lane the median seconds of each unit over its runs, and the lane's median as the default for a unit not measured yet. A database
/// A lane the plan's weighted stages can put units in that the database holds no measurement for is an error: there is nothing to deal by, and a guess would only hide that it lost its history.
fn weights_of(measured: &BTreeMap<String, BTreeMap<String, u64>>) -> Result<Value, String> {
    for lane in STAGES.iter().flat_map(|s| crate::infrastructure::ci_lanes::lanes_of_stage(s)) {
        if measured.get(&lane.name()).is_none_or(BTreeMap::is_empty) {
            return Err(format!("the CI database holds no measured unit of {}", lane.name()));
        }
    }
    let lanes = measured.iter().filter(|(_, u)| !u.is_empty()).map(|(lane, units)| (lane.clone(), lane_weights(units))).collect::<Map<_, _>>();
    Ok(json!({"schema": 2, "lanes": lanes}))
}

fn lane_weights(units: &BTreeMap<String, u64>) -> Value {
    let mut seconds: Vec<u64> = units.values().copied().collect();
    seconds.sort_unstable();
    let default = seconds.get(seconds.len() / 2).copied().unwrap_or(super::test_plan::SHARD_TARGET_S).max(FLOOR_S);
    let mut ordered: Vec<_> = units.iter().collect();
    ordered.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    json!({"default": default, "units": ordered.into_iter().map(|(key, value)| (key.clone(), json!(value))).collect::<Map<_, _>>()})
}

pub(crate) fn graph_weights<'a>(measured: &BTreeMap<String, BTreeMap<String, u64>>, lanes: impl Iterator<Item = &'a str>) -> Result<Value, String> {
    if measured.values().all(BTreeMap::is_empty) {
        return Err("the CI database holds no measured shard weights".into());
    }
    let empty = BTreeMap::new();
    let lanes = lanes.map(|lane| (lane.to_string(), lane_weights(measured.get(lane).unwrap_or(&empty)))).collect::<Map<_, _>>();
    Ok(json!({"schema": 2, "lanes": lanes}))
}

/// `--pin <path>`: write the weights the CI database measures to `path`, which the run's jobs read from beside their `wf` binary; an error when the database cannot give them.
fn pin_to(weights: Result<Value, String>, path: &str) -> Option<i32> {
    let weights = match weights {
        Ok(w) => w,
        Err(e) => return fail(e, "the CI database needs the measured runs `wf ci db merge` and `wf ci db pg-load` keep"),
    };
    match std::fs::write(path, format!("{}\n", serde_json::to_string_pretty(&weights).unwrap_or_default())) {
        Ok(()) => {
            println!("{}", json!({"ok": true, "pinned": path, "lanes": weights["lanes"].as_object().map_or(0, |m| m.len())}));
            Some(0)
        }
        Err(e) => fail(format!("{path}: {e}"), "--pin <path>"),
    }
}

fn fail(error: impl Into<String>, next: &str) -> Option<i32> {
    println!("{}", json!({ "ok": false, "error": error.into(), "next": next }));
    Some(1)
}

/// One stage of a run: the seconds each shard was predicted to carry (the committed weights of its units) and the seconds its units took.
pub struct StageReport {
    pub stage: String,
    pub predicted_s: Vec<Option<u64>>,
    pub actual_s: Vec<Option<u64>>,
}

/// The split of a run set against what it measured. A span does not record its shard, so both columns are for the re-dealt shards, not a measured per-shard time; only the per-unit error is measured. The deal is the one the plan makes (`assign_onto`, longest first, the typecheck deal starting from the flow
/// load of the machine it mirrors), recomputed over the units the run's spans name, and `counts` is how many shards each stage had.
pub fn report(spans: &[UnitSpan], counts: &BTreeMap<String, usize>) -> Vec<StageReport> {
    use crate::infrastructure::test_plan::{assign_onto, Weights};
    let mut by_stage: BTreeMap<&str, BTreeMap<&str, u64>> = BTreeMap::new();
    for u in spans.iter().filter(|u| weighted(&u.stage)) {
        *by_stage.entry(u.stage.as_str()).or_default().entry(u.unit.as_str()).or_default() += u.ms.unwrap_or(0).max(0) as u64;
    }
    let deal = |stage: &str, base: &[u64]| -> Option<(Vec<String>, Vec<usize>, Weights)> {
        let keys: Vec<String> = by_stage.get(stage)?.keys().map(|k| k.to_string()).collect();
        let weights = Weights::of_stage(stage);
        let count = counts.get(stage).copied().unwrap_or(1).max(1);
        let at = assign_onto(&keys, count, &weights, base);
        Some((keys, at, weights))
    };
    let flow_load = |count: usize| -> Vec<u64> {
        let mut load = vec![0u64; count];
        if let Some((keys, at, w)) = deal("flow-tests", &[]) {
            keys.iter().zip(at).for_each(|(k, s)| load[s.min(count - 1)] += w.cost(k));
        }
        load
    };
    let mut out = Vec::new();
    for stage in STAGES {
        let count = counts.get(stage).copied().unwrap_or(1).max(1);
        let base: Vec<u64> = if stage == "typecheck-lint-unit-tests" { let f = flow_load(count); (0..count).map(|s| f[count - 1 - s]).collect() } else { Vec::new() };
        let Some((keys, at, weights)) = deal(stage, &base) else { continue };
        let (mut predicted, mut actual) = (vec![0u64; count], vec![0u64; count]);
        for (key, shard) in keys.iter().zip(at) {
            predicted[shard] += weights.cost(key);
            actual[shard] += by_stage[stage][key.as_str()].div_ceil(1000);
        }
        out.push(StageReport { stage: stage.to_string(), predicted_s: predicted.into_iter().map(Some).collect(), actual_s: actual.into_iter().map(Some).collect() });
    }
    out
}

/// The report as the table the run's comment and `--report` print.
pub fn table(stages: &[StageReport], pinned: bool) -> String {
    let columns = if pinned { "Lane | Shard" } else { "Stage | Shard (re-dealt)" };
    let mut out = format!("| {columns} | Predicted work | Observed work | Off by |\n|---|---|---|---|---|\n");
    let seconds = |value: Option<u64>| value.map_or_else(|| "—".to_string(), |s| format!("{s} s"));
    for r in stages {
        for (i, (p, a)) in r.predicted_s.iter().zip(&r.actual_s).enumerate() {
            let delta = p.zip(*a).map_or_else(|| "—".to_string(), |(p, a)| format!("{:+} s", i128::from(a) - i128::from(p)));
            out.push_str(&format!("| {} | {}/{} | {} | {} | {delta} |\n", r.stage, i + 1, r.predicted_s.len(), seconds(*p), seconds(*a)));
        }
    }
    out
}

fn pinned_report(plan: &Value, weights: &Value, spans: &[UnitSpan]) -> Result<Vec<StageReport>, String> {
    let lanes = plan["shards"].as_object().ok_or("the test plan has no pinned shards")?;
    let mut actual_ms = BTreeMap::<String, BTreeMap<&str, u64>>::new();
    for span in spans.iter().filter(|u| matches!(u.outcome.as_str(), "ran" | "hit")) {
        let label = if lanes.contains_key(&span.stage) { Some(span.stage.clone()) } else { super::ci_lanes::of_label(&span.stage, &span.unit) };
        if let (Some(lane), Some(ms)) = (label, span.ms.and_then(|ms| u64::try_from(ms).ok())) {
            *actual_ms.entry(lane).or_default().entry(&span.unit).or_default() += ms;
        }
    }
    let mut reports = Vec::new();
    for (name, lane) in lanes.iter().filter(|(_, lane)| lane["scheduled"] != false) {
        let shards = lane["units"].as_array().ok_or_else(|| format!("{name} has no pinned shard list"))?;
        if shards.is_empty() {
            continue;
        }
        let weights = super::test_plan::Weights::checked_lane(weights, name)?;
        let measured = actual_ms.get(name);
        let mut report = StageReport { stage: name.clone(), predicted_s: Vec::new(), actual_s: Vec::new() };
        for shard in shards {
            let units = shard.as_array().filter(|units| !units.is_empty()).ok_or_else(|| format!("{name} has an empty or invalid pinned shard"))?;
            let units: Vec<&str> = units.iter().map(|u| u.as_str().ok_or_else(|| format!("{name} has an invalid pinned unit"))).collect::<Result<_, _>>()?;
            report.predicted_s.push(units.iter().map(|u| weights.units.get(*u).copied()).sum());
            let ms: Option<u64> = units.iter().map(|u| measured?.get(*u).copied()).sum();
            report.actual_s.push(ms.map(|ms| ms.div_ceil(1000)));
        }
        reports.push(report);
    }
    Ok(reports)
}

fn report_from_plan(path: &str, run: &str, spans: &[UnitSpan]) -> Result<Vec<StageReport>, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("{path}: {why}"))?;
    let plan: Value = serde_json::from_str(&text).map_err(|why| format!("{path}: {why}"))?;
    if plan["run"].as_str().is_some_and(|planned| planned != run) {
        return Err(format!("{path} belongs to a different run"));
    }
    if std::env::var("GITHUB_SHA").is_ok_and(|sha| !sha.is_empty() && plan["sha"] != sha) {
        return Err(format!("{path} belongs to a different commit"));
    }
    pinned_report(&plan, &super::test_plan::read_pinned_weights()?, spans)
}

/// How many shards each stage had, from the run's job names (`flow-tests (3/6)` is six shards of `flow-tests`; a `core-tests (1/3)` machine runs a flow and a
/// typecheck shard, so it counts for both).
pub fn shard_counts<'a>(jobs: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for name in jobs {
        let (stage, shard) = (crate::infrastructure::ci_timings::stage_name(name), crate::infrastructure::ci_timings::shard_of(name));
        let Some(total) = shard.split('/').nth(1).and_then(|t| t.parse::<usize>().ok()) else { continue };
        let stages: Vec<&str> = if stage == "core-tests" { vec!["flow-tests", "typecheck-lint-unit-tests"] } else { vec![stage.as_str()] };
        for s in stages {
            let slot = counts.entry(s.to_string()).or_insert(0);
            *slot = (*slot).max(total);
        }
    }
    counts
}

fn flags_help() -> &'static str {
    "wf ci plan shard-weights [--pin <path> [--from <SECRET>]] [--report [--run <id>] [--plan <path>] [--send]] [--db-file <path>]"
}

pub fn run(args: &[String]) -> Option<i32> {
    let (mut report_mode, mut send, mut history, mut run_id) = (false, false, None, None);
    let (mut pin, mut from, mut plan) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--pin" => pin = it.next().cloned(),
            "--from" => from = it.next().cloned(),
            "--report" => report_mode = true,
            "--send" => send = true,
            "--run" => run_id = it.next().cloned(),
            "--plan" => match it.next() {
                Some(path) if !path.starts_with("--") => plan = Some(path.clone()),
                _ => return fail("--plan requires the setup plan path", flags_help()),
            },
            "--db-file" => history = it.next().cloned(),
            other => return fail(format!("unknown argument {other}"), flags_help()),
        }
    }
    if plan.is_some() && (!report_mode || pin.is_some()) {
        return fail("--plan requires --report", flags_help());
    }
    if let (Some(path), Some(secret)) = (&pin, &from) {
        let weights = super::verify::nx_project_graph(&super::e2e_tests::repo()).and_then(|graph| {
            let measured = measure_pg(secret, graph)?;
            let lanes = super::ci_setup::lane_projects(graph, super::ci_setup::LanePlanScope::Hosted);
            graph_weights(&measured.seconds, lanes.iter().filter(|(_, (lane, _))| super::ci_nx_layout::runtime(lane)).map(|(name, _)| name.as_str()))
        });
        return pin_to(weights, path);
    }
    let work = match &history {
        None => Working::fetch(),
        Some(path) => Working::open_file(path),
    };
    let work = match work {
        Ok(w) => w,
        Err(e) => return fail(e, "check the Postgres secret (NEON_DATABASE_URL) and psql"),
    };
    if let Some(path) = pin {
        return pin_to(measure(&work.path).and_then(|m| weights_of(&m.seconds)), &path);
    }
    if report_mode {
        return report_run(&work, run_id, plan.as_deref(), send);
    }
    let Measured { seconds: measured, runs, unit_rows, task_rows } = match measure(&work.path) {
        Ok(m) => m,
        Err(e) => return fail(e, "check the Postgres secret (NEON_DATABASE_URL) and psql"),
    };
    println!("{}", json!({"ok": true, "runs": runs, "units": measured.values().map(BTreeMap::len).sum::<usize>(), "measuredBy": {"ci_units": unit_rows, "nx_tasks": task_rows}, "weights": weights_of(&measured).ok().map(|w| w["lanes"].clone())}));
    Some(0)
}

fn report_run(work: &Working, run_id: Option<String>, plan: Option<&str>, send: bool) -> Option<i32> {
    let run = match run_id.or_else(|| std::env::var("GITHUB_RUN_ID").ok().filter(|v| !v.is_empty())) {
        Some(r) => r,
        None => match ci_db::latest_unit_run_at(&work.path) {
            Ok(Some(id)) => id,
            Ok(None) => return fail("CI_UNIT holds no run yet", "run the shard stages in CI first, then `wf ci db merge`"),
            Err(e) => return fail(e, "check the Postgres secret (NEON_DATABASE_URL)"),
        },
    };
    let spans = match ci_db::units_of(&work.path, Some(&run)) {
        Ok(s) if plan.is_some() || !s.is_empty() => s,
        Ok(_) => return fail(format!("CI_UNIT holds no rows of run {run}"), "pass --run <id> of a run the report job has merged"),
        Err(e) => return fail(e, "check the Postgres secret (NEON_DATABASE_URL)"),
    };
    let (stages, source) = if let Some(path) = plan {
        match report_from_plan(path, &run, &spans) {
            Ok(stages) => (stages, "pinned setup plan"),
            Err(error) => return fail(error, "use the test-plan and clis artifacts from the same run"),
        }
    } else {
        let names = ci_db::job_names_at(&work.path, &run).unwrap_or_default();
        let counts = shard_counts(names.iter().map(String::as_str));
        (report(&spans, &counts), if counts.is_empty() { "fallback: CI_JOB holds no sharded job of this run, one shard per stage assumed" } else { "CI_JOB" })
    };
    if send {
        let mut gauges = wf_bucket::ci_metrics::Gauges::new();
        for r in &stages {
            for (i, (p, a)) in r.predicted_s.iter().zip(&r.actual_s).enumerate() {
                let shard = format!("{}/{}", i + 1, r.predicted_s.len());
                if let Some(p) = p {
                    gauges.set("ci.shard.predicted_s", &r.stage, &shard, *p as f64);
                }
                if let Some(a) = a {
                    gauges.set("ci.shard.actual_s", &r.stage, &shard, *a as f64);
                }
            }
        }
        gauges.send();
    }
    let (groups, label) = if plan.is_some() { ("lanes", "lane") } else { ("stages", "stage") };
    let rows: Vec<Value> = stages.iter().map(|r| json!({(label): r.stage, "shards": r.predicted_s.len(), "predicted_s": r.predicted_s, "actual_s": r.actual_s})).collect();
    println!("{}", json!({"ok": true, "run": run, (groups): rows, "shard_counts": source, "table": table(&stages, plan.is_some())}));
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_renamed_graph_lane_when_weights_are_pinned_then_it_has_an_explicit_unmeasured_table() {
        use super::super::test_plan::Weights;
        // Given measured history for the current flow lane and one lane removed from the graph
        let measured = BTreeMap::from([
            ("rust-flow".to_string(), BTreeMap::from([("crate-a".to_string(), 81)])),
            ("retired".to_string(), BTreeMap::from([("crate-b".to_string(), 99)])),
        ]);
        // When setup builds the snapshot for the current graph lanes
        let snapshot = graph_weights(&measured, ["rust-flow", "node-checks-priority"].into_iter()).unwrap();
        // Then the renamed lane can collect its first weights, but a missing or malformed entry fails on read
        assert_eq!(Weights::checked_lane(&snapshot, "rust-flow").unwrap().units["crate-a"], 81);
        assert!(Weights::checked_lane(&snapshot, "node-checks-priority").unwrap().units.is_empty());
        assert!(Weights::checked_lane(&snapshot, "retired").is_err());
        let mut malformed = snapshot;
        malformed["lanes"]["rust-flow"]["units"]["crate-a"] = json!(0);
        assert!(Weights::checked_lane(&malformed, "rust-flow").is_err());
        assert!(graph_weights(&BTreeMap::new(), ["rust-flow"].into_iter()).is_err());
    }

    fn row(run: &str, job: &str, task: &str, ms: u64) -> Value {
        json!({"RUN_ID": run, "JOB": job, "TASK": task, "MS": ms})
    }

    /// A graph whose tasks carry the given tags: `(project, target, tags)`.
    fn tagged(tasks: &[(&str, &str, &[&str])]) -> Value {
        let mut nodes = serde_json::Map::new();
        for (project, target, tags) in tasks {
            let node = nodes.entry(project.to_string()).or_insert_with(|| json!({"data": {"targets": {}}}));
            node["data"]["targets"][*target] = json!({"metadata": {"tags": tags}});
        }
        json!({"graph": {"nodes": nodes}})
    }

    #[test]
    fn given_current_and_historical_nx_rows_when_units_are_unmeasured_then_exact_tags_recover_the_current_lanes() {
        // Given a retagged Rust group, a reusable browser job, and an old crate removed from the current graph
        let graph = json!({"graph": {"nodes": {
            "crate-tool": {"data": {"tags": ["on:rust"], "targets": {
                "cargo-flow-heavy": {"metadata": {"tags": ["run:flow", "run:priority"]}}
            }}},
            "e2e-reader": {"data": {"targets": {
                "e2e-browser": {"metadata": {"tags": ["on:browser"]}}
            }}}
        }}});
        let rows = [
            row("1", "rust-flow", "crate-tool:cargo-flow-heavy", 44_000),
            row("2", "rust-flow-priority", "crate-tool:cargo-flow-heavy", 56_000),
            row("1", "e2e-tests", "e2e-reader:e2e-browser", 40_000),
            row("1", "flow-tests (1/3)", "crate-old:cargo-flow", 25_000),
        ];
        let unit_spans = [json!({"RUN_ID": "2", "STAGE": "browser", "UNIT": "reader", "MS": 52_000})];

        // When task durations fill in missing unit weights
        let weights = preferring_units(costs_of_units(&unit_spans), costs(&rows, Some(&graph)));

        // Then exact task tags recover the new group, span measurements win, and a task no longer in the graph counts for nothing in a graph read
        assert_eq!(weights["rust-flow-priority"]["crate-tool/heavy"], 56);
        assert_eq!(weights["browser"]["reader"], 52);
        assert!(!weights.contains_key("rust-flow"));
        // And a read with no graph (a sealed file) still names the old row's lane by its job's stage
        assert_eq!(costs(&rows[3..], None)["rust-flow"], BTreeMap::from([("crate-old".to_string(), 25)]));
    }

    #[test]
    fn given_flow_tasks_when_unit_of_is_read_then_each_qualified_target_has_its_own_unit() {
        assert_eq!(unit_of("flow", "mla-tamagui:test:flow:orca:2").as_deref(), Some("mla-tamagui/test:flow:orca:2"));
        assert_eq!(unit_of("flow", "mla-tamagui:test:flow:tamagui:4").as_deref(), Some("mla-tamagui/test:flow:tamagui:4"));
        assert_eq!(unit_of("flow", "feature-profile:test:flow:ui").as_deref(), Some("feature-profile/test:flow:ui"));
        assert_eq!(unit_of("flow", "mla-tamagui:test:flow:orca").as_deref(), Some("mla-tamagui/test:flow:orca"));
        assert_eq!(unit_of("flow", "mla-tamagui:test:flow").as_deref(), Some("mla-tamagui"));
        assert_eq!(unit_of("flow", "@app/remote-chat-agent:test:flow").as_deref(), Some("@app/remote-chat-agent/test:flow"));
        assert_eq!(unit_of("flow", "@app/remote-chat-agent:test:unit").as_deref(), Some("@app/remote-chat-agent/test:unit"));
    }

    #[test]
    fn given_an_integration_group_task_when_unit_of_is_read_then_the_group_is_a_unit_of_its_crate() {
        assert_eq!(unit_of("integration", "crate-t3-serve:cargo-integration-native_reconnect").as_deref(), Some("crate-t3-serve/native_reconnect"));
        assert_eq!(unit_of("integration", "crate-t3-serve:cargo-integration").as_deref(), Some("crate-t3-serve"));
        assert_eq!(unit_of("integration", "crate-t3-serve:replay-t3-core-core_http:2").as_deref(), Some("crate-t3-serve/replay-t3-core-core_http:2"));
    }

    #[test]
    fn given_a_core_tests_job_when_a_package_flow_task_is_read_then_it_counts_for_flow_tests_whatever_the_colons_in_its_target() {
        // Given the flow targets of a package (`test:flow`) and a crate (`cargo-flow`), and a unit target of a package
        // When the stage of each task of a core-tests job is read
        // Then both flow targets are flow-tests and the unit target is not
        assert_eq!(stage_of("core-tests (2/3)", "mla-tamagui:test:flow"), Some("flow-tests"));
        assert_eq!(stage_of("core-tests (2/3)", "@feature/coding-agent:test:flow"), Some("flow-tests"));
        assert_eq!(stage_of("core-tests (2/3)", "crate-wf:cargo-flow"), Some("flow-tests"));
        assert_eq!(stage_of("core-tests (2/3)", "@feature/coding-agent:test:unit"), None);
    }

    #[test]
    fn given_a_core_tests_job_when_costs_are_made_then_only_its_flow_tasks_count_for_flow_tests() {
        // Given a core-tests shard that ran a flow task and a typecheck task
        let rows = vec![row("1", "core-tests (1/3)", "crate-pipeline:cargo-flow", 40_000), row("1", "core-tests (1/3)", "crate-pipeline:typecheck", 90_000)];
        // When the costs are made
        let graph = tagged(&[("crate-pipeline", "cargo-flow", &["on:rust", "run:flow"]), ("crate-pipeline", "typecheck", &["on:rust", "run:checks"])]);
        let costs = costs(&rows, Some(&graph));
        // Then the flow stage holds the flow task's seconds and nothing of the typecheck
        assert_eq!(costs["rust-flow"]["crate-pipeline"], 40);
    }

    #[test]
    fn given_tasks_of_several_runs_when_costs_are_made_then_a_unit_is_the_median_of_its_runs_and_a_replay_group_is_its_own_unit() {
        // Given a crate's flow task and two integration tasks of one crate over three runs
        let rows = vec![
            row("1", "flow-tests (1/6)", "crate-pipeline:cargo-flow", 100_000),
            row("2", "flow-tests (2/6)", "crate-pipeline:cargo-flow", 200_000),
            row("3", "flow-tests (1/6)", "crate-pipeline:cargo-flow", 900_000),
            row("1", "integration-tests", "crate-t3-serve:replay-t3-core-core", 598_000),
            row("1", "integration-tests", "crate-t3-serve:cargo-integration", 40_500),
            row("1", "integration-tests", "crate-t3-serve:cargo-integration", 10_000),
            row("1", "deploy-build", "app:build", 1_000_000),
        ];

        // When the costs are made
        let graph = tagged(&[
            ("crate-pipeline", "cargo-flow", &["on:rust", "run:flow"]),
            ("crate-t3-serve", "replay-t3-core-core", &["run:integration"]),
            ("crate-t3-serve", "cargo-integration", &["run:integration"]),
        ]);
        let c = costs(&rows, Some(&graph));

        // Then the flow unit is the median run (200 s), the replay group is a unit of its own, the crate's other tasks add up, and a deploy task is no unit
        assert_eq!(c["rust-flow"]["crate-pipeline"], 200);
        assert_eq!(c["integration"]["crate-t3-serve/replay-t3-core-core"], 598);
        assert_eq!(c["integration"]["crate-t3-serve"], 51);
        assert!(!c.contains_key("deploy-build"));
    }

    #[test]
    fn given_typecheck_and_cli_e2e_tasks_when_costs_are_made_then_each_stage_holds_its_units_and_a_crates_smoke_and_e2e_tasks_add_up() {
        // Given a crate's unit and clippy tasks, its e2e and smoke tasks, and an e2e group task
        let rows = vec![
            row("1", "typecheck-lint-unit-tests", "crate-wf:cargo-unit", 52_000),
            row("1", "typecheck-lint-unit-tests", "crate-wf:cargo-clippy", 30_000),
            row("1", "cli-e2e-tests", "crate-wf:cargo-e2e", 43_000),
            row("1", "cli-e2e-tests", "crate-wf:cargo-e2e-smoke", 41_000),
            row("1", "cli-e2e-tests", "crate-wf-harness:cargo-e2e-record", 20_000),
        ];
        // When the costs are made
        let graph = tagged(&[
            ("crate-wf", "cargo-unit", &["on:rust", "run:checks"]),
            ("crate-wf", "cargo-clippy", &["on:rust", "run:checks"]),
            ("crate-wf", "cargo-e2e", &["run:cli-e2e"]),
            ("crate-wf", "cargo-e2e-smoke", &["run:cli-e2e"]),
            ("crate-wf-harness", "cargo-e2e-record", &["run:cli-e2e"]),
        ]);
        let c = costs(&rows, Some(&graph));
        // Then typecheck sums the crate's tasks, cli-e2e sums its crate and names a group as a unit of its own
        assert_eq!(c["rust-checks"]["crate-wf"], 82);
        assert_eq!(c["cli-e2e"]["crate-wf"], 84);
        assert_eq!(c["cli-e2e"]["crate-wf-harness/record"], 20);
    }

    #[test]
    fn given_measured_units_when_the_weights_are_made_then_each_lane_defaults_to_its_median_and_a_lane_without_a_measurement_is_an_error() {
        // Given every lane of the weighted stages measured with three units of 10, 20 and 300 s but one lane left out
        let units = || BTreeMap::from([("a".to_string(), 10u64), ("b".to_string(), 20), ("c".to_string(), 300)]);
        let mut measured: BTreeMap<String, BTreeMap<String, u64>> = STAGES.iter().flat_map(|s| crate::infrastructure::ci_lanes::lanes_of_stage(s)).map(|l| (l.name(), units())).collect();
        measured.remove("android");
        // When the weights are made
        let missing = weights_of(&measured);
        measured.insert("android".to_string(), units());
        let complete = weights_of(&measured).unwrap();
        // Then the missing lane is named in an error, and a complete set defaults each lane to the median 20 s with its units longest first
        assert!(missing.unwrap_err().contains("android"));
        assert_eq!(complete["lanes"]["browser"]["default"], 20);
        assert_eq!(complete["lanes"]["browser"]["units"].as_object().unwrap().keys().next().unwrap(), "c");
    }
}
