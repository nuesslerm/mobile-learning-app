//! The e2e tests (`e2e/*.lua`, each a scripted Lua test with a metadata header) and how a change picks them: `wf ci plan tests` lists
//! them with every other test a push needs, marking the focused ones a change reaches (or all focused ones, or named focused ones), and
//! `wf test run --lane` runs the exact tasks of a graph lane (`test_plan.rs`).
use wf_kit::args::Parsed;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What an e2e test declares in its header.
#[derive(Debug, PartialEq, Clone)]
pub struct E2eTest {
    pub name: String,
    pub script: Option<String>,
    pub platform: String,
    /// What the test runs against: `update` (the EAS Update CI published, Android) or `export` (a web export served on the
    /// runner, browser). The header's raw value until `per_platform` settles it for one harness; `wf test run` refuses any other.
    pub against: String,
    /// Seconds one run of this test may take (`timeout:` in the header); the default is 1200.
    pub timeout_s: Option<u64>,
    /// `units: a=1; a=2 b=3`: one short job per unit, each with its `--arg` values; none means one job for the whole script.
    pub units: Vec<Vec<String>>,
    /// `focus: true`: the only runbooks that run anywhere; to run another one, focus it.
    pub focus: bool,
    /// `deal: units`: every unit is a test of its own (`<test>--<unit>`), so the shards deal the units, not the whole script to one machine.
    pub deal_units: bool,
}

/// The name of one unit dealt on its own: the test and the unit's `k=v` pairs (`skin-gallery--skin-tamagui`), which is also its Nx project's name without `e2e-`.
pub fn unit_test_name(test: &str, pairs: &[String]) -> String {
    let tail: String = pairs.iter().map(|a| a.replace(['=', '/', ' '], "-")).collect::<Vec<_>>().join("-");
    format!("{test}--{tail}")
}

/// A `deal: units` test with several units becomes one test per unit; any other test stays as it is.
fn per_unit(t: E2eTest) -> Vec<E2eTest> {
    if !t.deal_units || t.units.len() < 2 {
        return vec![t];
    }
    t.units.iter().map(|unit| E2eTest { name: unit_test_name(&t.name, unit), units: vec![unit.clone()], ..t.clone() }).collect()
}

/// An e2e test from its file: the `--[[--- ... ---]]` header at the top of `e2e/<name>.lua` (one `key: value` a line); a
/// Lua file without one is a helper, not a test.
fn parse_test(path: &str, text: &str, include_candidates: bool) -> Option<E2eTest> {
    let body = text.strip_prefix("--[[---\n")?;
    let front = &body[..body.find("\n---]]")?];
    let name = Path::new(path).file_stem()?.to_string_lossy().to_string();
    let get = |key: &str| front.lines().find_map(|l| l.strip_prefix(&format!("{key}:"))).map(|v| v.trim().to_string());
    let mut units = get("units").into_iter().collect::<Vec<_>>();
    if include_candidates {
        units.extend(get("candidates"));
    }
    let units = units.iter().flat_map(|value| value.split(';'))
        .map(|entry| entry.split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .filter(|args| !args.is_empty()).collect();
    Some(E2eTest {
        name,
        script: Some(path.to_string()),
        platform: get("platform").unwrap_or_else(|| "android".to_string()),
        against: get("against").unwrap_or_default(),
        timeout_s: get("timeout").and_then(|v| v.parse().ok()),
        focus: get("focus").is_some_and(|v| v == "true"),
        deal_units: get("deal").is_some_and(|v| v == "units"),
        units,
    })
}

/// The focused tests with a script: focus alone picks what CI runs (owner, 18 Oct), not the files a change touched.
fn select(runbooks: &[E2eTest]) -> Vec<&E2eTest> {
    runbooks.iter().filter(|r| r.script.is_some() && r.focus).collect()
}

/// The repository the queue reads: `WF_TEST_REPO`, the worker's own clone on the VM, or the checkout we run in.
pub fn repo() -> PathBuf {
    match std::env::var_os("WF_TEST_REPO") {
        Some(r) if !r.is_empty() => PathBuf::from(r),
        _ if std::env::var("WF_SITE").as_deref() == Ok("vm") => PathBuf::from("/workspace/repos/wf-test"),
        _ => wf_kit::root::repo_root(),
    }
}

pub fn e2e_tests() -> Vec<E2eTest> {
    read_e2e_tests(false)
}

/// Explicit case selection can also run candidates outside the timed CI suite.
pub fn read_e2e_tests(include_candidates: bool) -> Vec<E2eTest> {
    let dir = std::env::var_os("WF_TEST_E2E_DIR").map(PathBuf::from).unwrap_or_else(|| repo().join("e2e"));
    let mut out: Vec<E2eTest> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "lua"))
        .filter_map(|e| parse_test(&format!("e2e/{}", e.file_name().to_string_lossy()), &std::fs::read_to_string(e.path()).ok()?, include_candidates))
        .flat_map(per_platform)
        .flat_map(per_unit)
        .collect();
    out.sort_by(|a, b| (&a.name, &a.platform).cmp(&(&b.name, &b.platform)));
    out
}

/// `platform: android, browser`: the same script is a test on each harness, each in its own CI stage.
fn per_platform(t: E2eTest) -> Vec<E2eTest> {
    t.platform.split(',').map(str::trim).filter(|p| !p.is_empty()).map(|p| E2eTest { platform: p.to_string(), against: against_for(&t.against, p), ..t.clone() }).collect()
}

/// `against:` for one harness: `android=update, browser=export` names one per harness, a bare value is every harness's, and
/// none is the harness's own (Android the update CI published, the browser a web export).
fn against_for(raw: &str, platform: &str) -> String {
    let named: Vec<(&str, &str)> = raw.split(',').filter_map(|pair| pair.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let bare = raw.trim();
    match named.iter().find(|(k, _)| *k == platform) {
        Some((_, v)) => v.to_string(),
        None if named.is_empty() && !bare.is_empty() => bare.to_string(),
        None if platform == "browser" => "export".to_string(),
        None => "update".to_string(),
    }
}

pub(crate) fn git(args: &[&str]) -> Option<String> {
    Command::new("git").args(args).current_dir(repo()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn head_sha() -> String {
    git(&["rev-parse", "HEAD"]).unwrap_or_default()
}


/// A unit's `k=v` pairs, sorted: the key a published run's `args` object is matched on.
pub fn unit_key(pairs: &[String]) -> String {
    let mut v = pairs.to_vec();
    v.sort();
    v.join(" ")
}

pub fn args_key(args: &Value) -> String {
    let pairs: Vec<String> = args.as_object().into_iter().flatten().filter(|(k, _)| !matches!(k.as_str(), "out" | "base" | "against")).map(|(k, v)| format!("{k}={}", v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect();
    unit_key(&pairs)
}

fn test_json(r: &E2eTest, selected: bool) -> Value {
    json!({ "name": r.name, "script": r.script, "platform": r.platform, "against": r.against, "focus": r.focus, "selected": selected })
}

/// Which runbooks a request names: explicit names, `--all`, or those a change touches (`--changed [--base <ref>]`).
pub fn pick(p: &Parsed, books: &[E2eTest]) -> Result<Vec<usize>, String> {
    let named: Vec<&str> = p.positional.iter().skip(1).map(String::as_str).collect();
    if !named.is_empty() {
        // a test on two harnesses is one entry per platform: a name picks them all, `--platform` keeps one
        let mut picked = Vec::new();
        for n in named {
            let all: Vec<usize> = (0..books.len()).filter(|i| books[*i].name == n).collect();
            if all.is_empty() {
                return Err(format!("no e2e test named {n} (e2e/{n}.lua with a header)"));
            }
            if !all.iter().any(|i| books[*i].focus && books[*i].script.is_some()) {
                return Err(format!("{n} is not focused: add `focus: true` to its front matter to run it"));
            }
            picked.extend(all.into_iter().filter(|i| books[*i].focus && books[*i].script.is_some()));
        }
        return Ok(picked);
    }
    if p.flag("all") {
        return Ok((0..books.len()).filter(|i| books[*i].script.is_some() && books[*i].focus).collect());
    }
    if p.flag("changed") {
        let picked: HashSet<String> = select(books).iter().map(|r| r.name.clone()).collect();
        return Ok((0..books.len()).filter(|i| picked.contains(&books[*i].name)).collect());
    }
    Ok(Vec::new())
}

/// `--base last-green`: the newest commit on dev whose CI run passed, so a run GitHub cancelled or a red one leaves its
/// tests to the next push; `<sha>~1` when gh cannot answer or none is an ancestor. Default HEAD~1.
pub(crate) fn resolve_base(raw: Option<&str>, sha: &str) -> String {
    match raw {
        None => "HEAD~1".to_string(),
        Some("last-green") => last_green(sha).unwrap_or_else(|| format!("{sha}~1")),
        Some(b) => b.to_string(),
    }
}

/// The workflow file this run belongs to (the caller's, `GITHUB_WORKFLOW_REF` names it): the one hosted workflow's last green is the last run in which every area passed. `ci-compiled-graph.yml` outside Actions.
fn workflow_file(reference: Option<&str>) -> String {
    reference.and_then(|r| r.split_once(".github/workflows/")).and_then(|(_, rest)| rest.split('@').next()).filter(|f| f.starts_with("ci-compiled") && f.ends_with(".yml")).map_or_else(|| "ci-compiled-graph.yml".to_string(), str::to_string)
}

fn last_green(sha: &str) -> Option<String> {
    let repo_name = std::env::var("GITHUB_REPOSITORY").ok()?;
    let workflow = workflow_file(std::env::var("GITHUB_WORKFLOW_REF").ok().as_deref());
    let _span = wf_kit::performance::external("gh");
    let out = Command::new("gh")
        .args(["run", "list", "-R", &repo_name, "--workflow", &workflow, "--branch", "dev", "--status", "success", "--limit", "30", "--json", "headSha", "--jq", ".[].headSha"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|green| !green.is_empty() && Command::new("git").args(["merge-base", "--is-ancestor", green, sha]).current_dir(repo()).status().is_ok_and(|s| s.success()))
        .map(str::to_string)
}

fn pin_graph_lanes(plan: &mut Value) -> Result<(), String> {
    let graph = super::verify::nx_project_graph(&repo())?;
    super::ci_setup::pin_lanes(plan, graph, super::ci_setup::LanePlanScope::Local).map(|_| ())
}

/// `wf ci plan tests`: every stage's tests as JSON, or the e2e tests with the picked ones marked.
pub(crate) fn plan(p: &Parsed) -> i32 {
    let sha = p.val("sha").map(str::to_string).unwrap_or_else(head_sha);
    let books = e2e_tests();
    let mut picked = match pick(p, &books) {
        Ok(v) => v,
        Err(e) => {
            wf_kit::wf_err!("wf: {e}");
            return 1;
        }
    };
    if let Some(platform) = p.val("platform") {
        picked.retain(|i| books[*i].platform == platform);
    }
    let scripted: Vec<usize> = (0..books.len()).filter(|i| books[*i].script.is_some()).collect();
    let rows: Vec<Value> = scripted.iter().map(|i| test_json(&books[*i], picked.contains(i))).collect();
    // every stage's tests, package tests included (crate::infrastructure::test_plan)
    let named: Vec<String> = p.positional.iter().skip(1).cloned().collect();
    let base = resolve_base(p.val("base"), &sha);
    let scope = if !named.is_empty() {
        crate::infrastructure::test_plan::Scope::Named(named)
    } else if p.flag("all") {
        crate::infrastructure::test_plan::Scope::All
    } else if p.flag("changed") {
        match git(&["diff", "--name-only", "--no-renames", "-z", &base, &sha]) {
            Some(out) => crate::infrastructure::test_plan::Scope::Changed(out.split_terminator('\0').map(str::to_string).collect()),
            None => {
                println!("{}", json!({ "error": format!("cannot plan: git diff {base} {sha} failed") }));
                return 1;
            }
        }
    } else {
        crate::infrastructure::test_plan::Scope::Named(Vec::new())
    };
    let packages = match crate::infrastructure::verify::planned_packages(&repo()) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", json!({ "error": format!("cannot plan: the workspace packages are unreadable: {e}") }));
            return 1;
        }
    };
    let mut planned = match crate::infrastructure::test_plan::plan(&repo(), &sha, p.flag("changed").then_some(base.as_str()), &scope, &books, &packages) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", json!({ "error": format!("cannot plan: {e}") }));
            return 1;
        }
    };
    if let Some(list) = p.val("force") {
        let names: Vec<String> = list.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect();
        match crate::infrastructure::test_plan::plan(&repo(), &sha, None, &crate::infrastructure::test_plan::Scope::All, &books, &packages) {
            Ok(everything) => crate::infrastructure::test_plan::force(&mut planned, &everything, &names),
            Err(e) => {
                println!("{}", json!({ "error": format!("cannot plan: {e}") }));
                return 1;
            }
        }
    }
    if let Some(area) = p.val("area").filter(|a| *a != "all") {
        if !crate::infrastructure::test_plan::AREAS.contains(&area) {
            println!("{}", json!({ "error": format!("--area {area}: one of all, {}", crate::infrastructure::test_plan::AREAS.join(", ")) }));
            return 2;
        }
        crate::infrastructure::test_plan::retain_area(&mut planned, area);
    }
    planned["tests"] = json!(rows);
    if p.flag("lanes") {
        if let Err(why) = pin_graph_lanes(&mut planned) {
            println!("{}", json!({"error": format!("cannot plan lanes: {why}")}));
            return 1;
        }
        if let Some(platform) = p.val("platform") {
            if let Some(tests) = planned["tests"].as_array_mut() {
                tests.retain(|test| test["platform"].as_str().is_none_or(|value| value == platform));
            }
        }
        if p.flag("github-output") {
            if let Err(why) = super::ci_plan::github_output(&[("plan", planned.to_string())]) {
                wf_kit::wf_err!("wf: {why}");
                return 1;
            }
        }
        println!("{planned}");
        return 0;
    }
    if p.flag("github-output") {
        let Some(path) = std::env::var_os("GITHUB_OUTPUT") else {
            wf_kit::wf_err!("wf: --github-output needs GITHUB_OUTPUT");
            return 1;
        };
        use std::io::Write;
        let written = std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| f.write_all(crate::infrastructure::test_plan::github_output(&planned).as_bytes()));
        if let Err(e) = written {
            wf_kit::wf_err!("wf: cannot write GITHUB_OUTPUT: {e}");
            return 1;
        }
    }
    if p.flag("json") || p.flag("github-output") {
        println!("{planned}");
    } else {
        for i in &scripted {
            println!("{} {} {} {}", if picked.contains(i) { "*" } else { " " }, books[*i].name, books[*i].platform, books[*i].script.as_deref().unwrap_or(""));
        }
    }
    0
}

/// `wf test run --lane <lane> [--plan <file>]`: the lane's tasks from the plan CI wrote (or, without
/// `--plan`, from a plan of this commit's change against HEAD~1).
pub(crate) fn run_lane(args: &[String]) -> i32 {
    let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let (args, forwarded) = args.split_at(split);
    let usage = |error: &str| {
        println!("{}", json!({"ok": false, "error": error, "next": "wf test run --lane <lane> [--plan <file>]"}));
        2
    };
    if args.iter().any(|arg| arg == "--stage") {
        return usage("--stage was removed. Use the lane name from `wf ci plan tests --lanes`");
    }
    let mut lane = None;
    let mut plan_file = None;
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            flag @ ("--lane" | "--plan") => {
                let Some(value) = args.get(i + 1).filter(|value| !value.is_empty() && !value.starts_with("--")) else {
                    return usage(&format!("{flag} requires a value"));
                };
                let destination = if flag == "--lane" { &mut lane } else { &mut plan_file };
                if destination.replace(value.as_str()).is_some() {
                    return usage(&format!("{flag} can only be supplied once"));
                }
                i += 2;
            }
            _ => {
                rest.push(args[i].clone());
                i += 1;
            }
        }
    }
    let Some(lane) = lane else { return usage("--lane requires a graph lane name") };
    rest.extend_from_slice(forwarded);
    let mut plan: Value = match plan_file {
        Some(f) => match std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            Some(v) => v,
            None => {
                println!("{}", json!({ "error": format!("cannot read the plan {f}"), "next": "wf ci plan tests --changed --base <ref> --lanes > plan.json" }));
                return 1;
            }
        },
        None => {
            let sha = head_sha();
            let Some(changes) = git(&["diff", "--name-only", "--no-renames", "-z", "HEAD~1", &sha]) else {
                println!("{}", json!({"error": "cannot plan: git diff HEAD~1 HEAD failed"}));
                return 1;
            };
            let files = changes.split_terminator('\0').map(str::to_string).collect();
            let packages = match super::verify::planned_packages(&repo()) {
                Ok(packages) => packages,
                Err(why) => {
                    println!("{}", json!({"error": format!("cannot plan: {why}")}));
                    return 1;
                }
            };
            match crate::infrastructure::test_plan::plan(&repo(), &sha, Some("HEAD~1"), &crate::infrastructure::test_plan::Scope::Changed(files), &e2e_tests(), &packages) {
                Ok(v) => v,
                Err(e) => {
                    println!("{}", json!({ "error": format!("cannot plan: {e}") }));
                    return 1;
                }
            }
        }
    };
    if plan_file.is_none() {
        if let Err(why) = pin_graph_lanes(&mut plan) {
            println!("{}", json!({"error": format!("cannot plan lanes: {why}")}));
            return 1;
        }
    }
    if !plan["lanes"].is_object() || !plan["tests"].is_array() || plan.get("stages").is_some() {
        println!("{}", json!({"error": "--lane needs a graph lane plan", "next": "wf ci plan tests --changed --base <ref> --lanes > plan.json"}));
        return 2;
    }
    crate::infrastructure::test_plan::run_pinned_lane(lane, &plan, &rest)
}

#[cfg(test)]
mod workflow_file_tests {
    use super::workflow_file;

    #[test]
    fn given_the_workflow_ref_of_a_caller_when_the_file_is_read_then_the_hosted_workflow_is_its_own_and_anything_else_is_the_default() {
        assert_eq!(workflow_file(Some("o/r/.github/workflows/ci-compiled-graph.yml@refs/heads/dev")), "ci-compiled-graph.yml");
        assert_eq!(workflow_file(None), "ci-compiled-graph.yml");
    }
}

#[cfg(test)]
mod case_selection_tests {
    use super::parse_test;

    #[test]
    fn given_a_candidate_when_reading_the_suite_then_only_explicit_case_selection_includes_it() {
        let header = "--[[---\nunits: case=core; case=retained\ncandidates: case=extra\n---]]";
        let suite = |include_candidates| parse_test("native.lua", header, include_candidates).unwrap().units;
        assert_eq!(suite(false), [vec!["case=core"], vec!["case=retained"]]);
        assert_eq!(suite(true), [vec!["case=core"], vec!["case=retained"], vec!["case=extra"]]);
    }
}

#[cfg(test)]
mod deal_units_tests {
    use super::{parse_test, per_unit};

    fn expand(header: &str) -> Vec<(String, usize)> {
        let test = parse_test("skins.lua", header, false).unwrap();
        per_unit(test).into_iter().map(|t| (t.name, t.units.len())).collect()
    }

    #[test]
    fn given_deal_units_when_the_catalog_is_read_then_each_unit_is_a_test_of_its_own() {
        let names = expand("--[[---\nunits: skin=tamagui; skin=orca\ndeal: units\n---]]");
        assert_eq!(names, [("skins--skin-tamagui".to_string(), 1), ("skins--skin-orca".to_string(), 1)]);
    }

    #[test]
    fn given_no_deal_header_when_the_catalog_is_read_then_the_test_stays_whole() {
        let names = expand("--[[---\nunits: skin=tamagui; skin=orca\n---]]");
        assert_eq!(names, [("skins".to_string(), 2)]);
    }
}
