//! The e2e tests (`e2e/*.lua`, each a scripted Lua test with a metadata header) and which of them a request names: `wf ci plan tests` lists them
//! all and marks the focused ones it picked.
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// The name of one unit dealt on its own: the test and the unit's `k=v` pairs (`skin-gallery--skin-tamagui`), which is also its project's name without `e2e-`.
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
    waits::output(Command::new("git").args(args).current_dir(repo()), waits::TOOL_DEADLINE).ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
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

/// Which runbooks a request names: explicit names, or every focused one (`--all`, `--changed`).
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
    // focus alone picks what CI runs (owner, 18 Oct), not the files a change touched
    if p.flag("all") || p.flag("changed") {
        return Ok((0..books.len()).filter(|i| books[*i].script.is_some() && books[*i].focus).collect());
    }
    Ok(Vec::new())
}

const LIST: Spec = Spec { values: &["sha", "platform"], flags: &["json", "changed", "all"], positional: Positional::Any, ..Spec::NONE };

/// `wf ci plan tests`: every e2e test with a script, each with whether the request picks it.
pub(crate) fn list(args: &[String]) -> Option<i32> {
    let words: Vec<String> = std::iter::once("tests".to_string()).chain(args.iter().cloned()).collect();
    let p = parse_spec(&words, &LIST)?;
    let books = e2e_tests();
    let mut picked = match pick(&p, &books) {
        Ok(picked) => picked,
        Err(why) => {
            wf_kit::wf_err!("wf: {why}");
            return Some(1);
        }
    };
    if let Some(platform) = p.val("platform") {
        picked.retain(|i| books[*i].platform == platform);
    }
    let scripted = (0..books.len()).filter(|i| books[*i].script.is_some());
    if p.flag("json") {
        let tests: Vec<Value> = scripted.map(|i| test_json(&books[i], picked.contains(&i))).collect();
        println!("{}", json!({ "sha": p.val("sha").map_or_else(head_sha, str::to_string), "tests": tests }));
    } else {
        for i in scripted {
            println!("{} {} {} {}", if picked.contains(&i) { "*" } else { " " }, books[i].name, books[i].platform, books[i].script.as_deref().unwrap_or(""));
        }
    }
    Some(0)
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
