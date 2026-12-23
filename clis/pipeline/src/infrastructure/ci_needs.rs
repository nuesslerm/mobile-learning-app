//! `wf ci plan needs`: the tools a pinned lane shard installs, from its task list and `data/test-needs.json`.
use crate::infrastructure::ci_plan::github_output;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) const TOOLS: [&str; 9] = ["playwright", "ffmpeg", "restic-sqlite", "bun", "java", "rust", "references", "opencode", "browser-harness"];

pub(crate) fn mapping() -> Value {
    serde_json::from_str(include_str!("../../data/test-needs.json")).expect("test-needs.json parses")
}

fn unit_name(t: &Value) -> &str {
    t["package"].as_str().or_else(|| t["crate"].as_str()).unwrap_or_default()
}

/// The tools the units of the machine need; every tool when a unit is not listed.
fn tools_for_units(units: &[Value], map: &Value) -> BTreeSet<&'static str> {
    let mut tools = BTreeSet::new();
    for t in units {
        match map["units"][unit_name(t)].as_array() {
            Some(listed) => tools.extend(TOOLS.iter().copied().filter(|k| listed.iter().any(|l| l == k))),
            None => return TOOLS.iter().copied().collect(),
        }
    }
    tools
}

/// An integration shard always needs rust and the reference trees; Chromium only when it holds a unit not listed as browserless (`integration.browserless` of the data: an exact
/// unit key, or a prefix ending in `*`), so a unit added tomorrow gets the browser and the mistake costs time, never a red shard.
fn integration_tools(units: &[Value], map: &Value) -> Result<BTreeSet<&'static str>, String> {
    let browserless = map["integration"]["browserless"].as_array().ok_or("the tools map needs an integration.browserless list")?;
    let browserless: Vec<&str> = browserless.iter().map(|key| key.as_str().ok_or("integration.browserless must contain unit names")).collect::<Result<_, _>>()?;
    let free = |key: &str| browserless.iter().any(|b| b.strip_suffix('*').map_or(key == *b, |prefix| key.starts_with(prefix)));
    let mut tools = BTreeSet::from(["rust", "references"]);
    if units.iter().any(|unit| !free(&crate::infrastructure::test_plan::unit_key(unit))) {
        tools.insert("playwright");
    }
    Ok(tools)
}

pub(crate) fn run(args: &[String]) -> Option<i32> {
    use wf_kit::args::{parse_spec, Positional, Spec};
    let spec = Spec { values: &["lane", "shard", "count", "plan"], flags: &["github-output"], positional: Positional::None, ..Spec::NONE };
    let p = parse_spec(args, &spec)?;
    let refuse = |error: &str| {
        println!("{}", json!({ "schema": "ci-plan/1", "ok": false, "error": error, "next": "wf ci plan needs --lane integration --shard 1 --count 6 --plan plan.json", "warnings": [] }));
        Some(2)
    };
    let Some(lane) = p.val("lane") else { return refuse("needs wants --lane <lane>") };
    let (Some(plan_path), Some(shard), Some(count)) = (p.val("plan"), p.val("shard").and_then(|s| s.parse::<usize>().ok()), p.val("count").and_then(|s| s.parse::<usize>().ok())) else {
        return refuse("needs wants --plan, --shard and --count");
    };
    if shard < 1 || shard > count {
        return refuse("--shard is from 1 to --count");
    }
    let plan: Value = match std::fs::read_to_string(plan_path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) {
        Ok(plan) => plan,
        Err(e) => return refuse(&format!("cannot read the plan {plan_path}: {e}")),
    };
    let Some(tags) = plan["lanes"][lane].as_array() else { return refuse(&format!("lane {lane} is absent from the pinned test plan")) };
    let Some(definition) = super::ci_lanes::Lane::from_tags(tags.iter().filter_map(Value::as_str)).filter(|definition| definition.name() == lane) else {
        return refuse(&format!("lane {lane} does not match the tags in the pinned test plan"));
    };
    let units = match super::test_plan::shard_in_lane(lane, &plan, shard, count) {
        Ok(units) => units,
        Err(why) => return refuse(&why),
    };
    let map = mapping();
    let tools = if definition.has("integration") {
        match integration_tools(&units, &map) {
            Ok(tools) => tools,
            Err(error) => return refuse(&error),
        }
    } else {
        tools_for_units(&units, &map)
    };
    let pairs: Vec<(&str, String)> = TOOLS.iter().map(|k| (*k, tools.contains(k).to_string())).collect();
    println!("{}", Value::Object(pairs.iter().map(|(k, v)| (k.to_string(), json!(v == "true"))).collect()));
    if p.flag("github-output") {
        if let Err(e) = github_output(&pairs) {
            return refuse(&e);
        }
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integration(crate_name: &str, group: Option<&str>) -> Value {
        let mut t = json!({"kind": "integration", "crate": crate_name, "dir": format!("clis/{crate_name}"), "manifest": "clis/Cargo.toml", "why": ["all"]});
        if let Some(g) = group {
            t["group"] = json!(g);
        }
        t
    }

    fn tools(units: &[Value]) -> Vec<&'static str> {
        integration_tools(units, &mapping()).unwrap().into_iter().collect()
    }

    #[test]
    fn given_a_shard_of_only_replay_groups_when_asked_then_it_installs_no_chromium() {
        // Given a shard holding two replay groups and a crate with no browser test
        let units = [integration("t3-serve", Some("replay-t3-core-attachments")), integration("orca-serve", Some("replay-orca-map-git")), integration("conductor-serve", None)];
        // When its tools are asked for
        // Then rust and the reference trees stay and Chromium is left out
        assert_eq!(tools(&units), vec!["references", "rust"]);
    }

    #[test]
    fn given_a_shard_holding_the_ungrouped_orca_serve_suite_when_asked_then_chromium_is_installed() {
        // Given a shard holding orca-serve's own tests, which include the browser rows
        // When its tools are asked for
        // Then Chromium is installed beside the rest
        assert_eq!(tools(&[integration("orca-serve", None)]), vec!["playwright", "references", "rust"]);
    }

    #[test]
    fn given_a_unit_the_data_does_not_list_when_asked_then_chromium_is_installed() {
        // Given a crate added yesterday that nobody classified
        // When its tools are asked for
        // Then it gets the browser, so the mistake costs time and never a red shard
        assert!(tools(&[integration("a-crate-added-yesterday", None)]).contains(&"playwright"));
    }

}
