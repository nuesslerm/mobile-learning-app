//! A CI lane is whatever `on:*` and `run:*` tags a task carries: the tags of its project plus the `metadata.tags` of its Nx target. The lane is named by the
//! sorted tags' values joined with `-` (`on:rust` + `run:checks` is `rust-checks`), the step template is the one tag value that names a template, and the
//! lanes of a workflow are whatever the graph's tasks name. Nothing here lists lanes; `on:` sorts before `run:`, so the toolchain leads the name.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const ON: &str = "on:";
pub const RUN: &str = "run:";

/// A lane is its tags (`on:rust`, `run:checks`); its name is derived from them (`rust-checks`), never stored.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lane {
    pub tags: BTreeSet<String>,
}

impl Lane {
    pub fn from_tags<'a>(tags: impl IntoIterator<Item = &'a str>) -> Option<Lane> {
        let tags: BTreeSet<String> = tags.into_iter().filter(|t| t.starts_with(ON) || t.starts_with(RUN)).map(str::to_string).collect();
        if tags.is_empty() {
            return None;
        }
        Some(Lane { tags })
    }

    /// The values of the sorted tags joined with `-`.
    pub fn name(&self) -> String {
        self.tags.iter().map(|t| t.split_once(':').map_or(t.as_str(), |(_, v)| v)).collect::<Vec<_>>().join("-")
    }

    /// The values of the tags: `rust`, `checks`.
    pub fn values(&self) -> impl Iterator<Item = &str> {
        self.tags.iter().filter_map(|t| t.split_once(':').map(|(_, v)| v))
    }

    pub fn has(&self, value: &str) -> bool {
        self.values().any(|v| v == value)
    }

    pub fn manual_only(&self) -> bool {
        self.tags.contains("run:deployment-verification")
    }

    /// The step template: the one tag value that is a key of `templates`. None or several is an error naming the lane.
    pub fn template<'a>(&self, templates: &'a Value) -> Result<&'a Value, String> {
        let named: Vec<&str> = self.values().filter(|v| templates.get(*v).is_some()).collect();
        match named.as_slice() {
            [one] => Ok(&templates[*one]),
            [] => Err(format!("lane {} has no tag naming a step template", self.name())),
            many => Err(format!("lane {} has several tags naming a step template: {}", self.name(), many.join(", "))),
        }
    }

    /// What the lane's units are called in the weights: the `run:` kind, or `e2e` for a lane that runs on a device or browser.
    pub fn kind(&self) -> &str {
        self.tags.iter().find_map(|t| t.strip_prefix(RUN)).unwrap_or("e2e")
    }
}

/// Maps a historical CI record to its current lane tags, using the toolchain for labels shared by Rust and Node.
pub fn of_stage(stage: &str, rust: bool) -> Option<Lane> {
    let toolchain = if rust { "on:rust" } else { "on:node" };
    let tags: &[&str] = match stage {
        "typecheck-lint-unit-tests" => &[toolchain, "run:checks"],
        "flow-tests" => &[toolchain, "run:flow"],
        "integration-tests" => &["run:integration"],
        "cli-e2e-tests" => &["run:cli-e2e"],
        "browser-e2e-tests" => &["on:browser"],
        "android-e2e-tests" => &["on:android"],
        "ios-e2e-tests" => &["on:macos"],
        _ => return None,
    };
    Lane::from_tags(tags.iter().copied())
}

/// Every lane a stage's entries can land in: both toolchains for a stage that holds both.
pub fn lanes_of_stage(stage: &str) -> Vec<Lane> {
    [true, false].into_iter().filter_map(|rust| of_stage(stage, rust)).collect::<BTreeSet<_>>().into_iter().collect()
}

/// The lane a row of the CI database counts for: its label is a stage (rows measured before lanes) or already a lane name.
pub fn of_label(label: &str, unit: &str) -> Option<String> {
    match of_stage(label, unit.starts_with("crate-")) {
        Some(lane) => Some(lane.name()),
        None if label.ends_with("-tests") || label == "macos" => None,
        None => Some(label.to_string()),
    }
}

fn strings(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

fn target_lane(node: &Value, target: &Value) -> Option<Lane> {
    Lane::from_tags(strings(&node["tags"]).chain(strings(&target["metadata"]["tags"])))
}

pub(crate) fn task_lane(graph: &Value, id: &str) -> Option<Lane> {
    let (project, target) = id.split_once(':')?;
    let node = &graph["graph"]["nodes"][project]["data"];
    let target = node["targets"].get(target)?;
    if target["metadata"]["job"].is_string() {
        return None;
    }
    target_lane(node, target)
}

/// The lane of every task `ids` (`project:target`) of an Nx project graph document. A task with no `on:`/`run:` tag at all is an error naming every such id; a task with `metadata.job` is skipped.
pub fn read(doc: &Value, ids: &[String]) -> Result<BTreeMap<String, Lane>, String> {
    let mut lanes = BTreeMap::new();
    let mut untagged = Vec::new();
    for id in ids {
        let (project, target) = id.split_once(':').unwrap_or((id, ""));
        let node = &doc["graph"]["nodes"][project]["data"];
        // a task that names a workflow job of its own (`metadata.job`, such as `crate-wf:build`) is scaffold: it is no lane's task and no error
        if node["targets"][target]["metadata"]["job"].is_string() {
            continue;
        }
        match target_lane(node, &node["targets"][target]) {
            Some(lane) => {
                lanes.insert(id.clone(), lane);
            }
            None => untagged.push(id.as_str()),
        }
    }
    if untagged.is_empty() {
        Ok(lanes)
    } else {
        Err(format!("{} task(s) carry no `on:`/`run:` tag (set `metadata.tags` where the target is defined or `tags` on the project): {}", untagged.len(), untagged.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn graph() -> Value {
        json!({"graph": {"nodes": {
            "crate-a": {"data": {"tags": ["scope:core"], "targets": {"build": {"metadata": {"job": "wf-build"}}, "cargo-unit": {"metadata": {"tags": ["on:rust", "run:checks"]}}, "cargo-e2e": {"metadata": {"tags": ["run:cli-e2e"]}}, "stray": {}}}},
            "pkg": {"data": {"tags": ["on:node"], "targets": {"lint": {"metadata": {"tags": ["run:checks"]}}}}},
            "e2e-x": {"data": {"targets": {"e2e-browser": {"metadata": {"tags": ["on:browser"]}}}}},
        }}})
    }

    #[test]
    fn given_project_and_target_tags_when_a_lane_is_read_then_it_is_their_sorted_values_and_foreign_tags_are_ignored() {
        // Given a crate whose target carries both tags, and a package tagged on:node whose target adds run:checks
        let ids: Vec<String> = ["crate-a:cargo-unit", "pkg:lint", "e2e-x:e2e-browser"].iter().map(|s| s.to_string()).collect();
        // When the lanes are read
        let lanes = read(&graph(), &ids).unwrap();
        // Then each is named by its sorted tag values, the scope tag taking no part
        assert_eq!(lanes["crate-a:cargo-unit"].name(), "rust-checks");
        assert_eq!(lanes["pkg:lint"].name(), "node-checks");
        // And a scaffold task naming its own job is neither a lane's nor an error
        assert!(read(&graph(), &["crate-a:build".to_string()]).unwrap().is_empty());
        assert_eq!(lanes["e2e-x:e2e-browser"].name(), "browser");
    }

    #[test]
    fn given_a_ring_tag_on_a_target_when_a_lane_is_read_then_the_lane_and_its_template_are_unchanged() {
        // Given the same flow task with and without a `ring:ui` tag
        let doc = |ring: bool| json!({"graph": {"nodes": {"feature-a": {"data": {"tags": [], "targets": {"test:flow:ui": {"metadata": {"tags": if ring { json!(["on:node", "run:flow", "ring:ui"]) } else { json!(["on:node", "run:flow"]) }}}}}}}}});
        let ids = vec!["feature-a:test:flow:ui".to_string()];
        // When both are read
        let (plain, ringed) = (read(&doc(false), &ids).unwrap(), read(&doc(true), &ids).unwrap());
        // Then the ring tag takes no part: same lane, same name, same tags, and a ring-only task is still untagged
        assert_eq!(plain, ringed);
        assert_eq!(ringed["feature-a:test:flow:ui"].name(), "node-flow");
        assert!(Lane::from_tags(["ring:ui"]).is_none());
        let templates = json!({"node": {"id": 1}});
        assert_eq!(ringed["feature-a:test:flow:ui"].template(&templates).unwrap()["id"], 1);
    }

    #[test]
    fn given_a_package_with_two_kinds_of_target_when_read_then_it_has_two_lanes() {
        // Given one project with a checks target and a cli-e2e target
        let ids = vec!["crate-a:cargo-unit".to_string(), "crate-a:cargo-e2e".to_string()];
        // When read
        let lanes = read(&graph(), &ids).unwrap();
        // Then one project sits in two lanes, the e2e one carrying only its kind
        assert_eq!((lanes["crate-a:cargo-unit"].name().as_str(), lanes["crate-a:cargo-e2e"].name().as_str()), ("rust-checks", "cli-e2e"));
    }

    #[test]
    fn given_tasks_without_a_lane_tag_when_read_then_the_error_names_every_one() {
        // Given two tasks whose target has no tags and whose project has none that matter
        let ids = vec!["crate-a:stray".to_string(), "e2e-x:other".to_string(), "pkg:lint".to_string()];
        // When read
        let error = read(&graph(), &ids).unwrap_err();
        // Then both offenders are named and the tagged one is not
        assert!(error.contains("crate-a:stray, e2e-x:other") && !error.contains("pkg:lint"), "{error}");
    }

    #[test]
    fn given_a_stage_and_a_unit_when_its_lane_is_derived_then_the_toolchain_follows_the_unit_and_a_lane_name_passes_through() {
        // Given units of the flow stage and rows labelled by stage or by lane
        // When labelled lanes are derived
        // Then a crate unit is rust, a package unit node, a lone-kind stage ignores the toolchain, and a lane label is kept
        assert_eq!(of_label("flow-tests", "crate-wf").as_deref(), Some("rust-flow"));
        assert_eq!(of_label("flow-tests", "@app/x").as_deref(), Some("node-flow"));
        assert_eq!(of_label("integration-tests", "crate-wf/replay").as_deref(), Some("integration"));
        assert_eq!(of_label("node-checks", "@app/x").as_deref(), Some("node-checks"));
        assert_eq!(of_label("deployment-verification-tests", "x"), None);
        assert_eq!(lanes_of_stage("typecheck-lint-unit-tests").iter().map(Lane::name).collect::<Vec<_>>(), ["node-checks", "rust-checks"]);
    }

    #[test]
    fn given_a_lane_is_derived_then_it_is_the_one_tag_value_that_names_a_template() {
        // Given templates for rust and integration
        let templates = json!({"rust": {"id": 1}, "integration": {"id": 2}});
        let lane = |tags: &[&str]| Lane::from_tags(tags.iter().copied()).unwrap();
        // When derived
        // Then rust+checks is the rust template, a lone integration tag its own, and zero or two matches are errors
        assert_eq!(lane(&["on:rust", "run:checks"]).template(&templates).unwrap()["id"], 1);
        assert_eq!(lane(&["run:integration"]).template(&templates).unwrap()["id"], 2);
        assert!(lane(&["run:flow"]).template(&templates).unwrap_err().contains("no tag naming a step template"));
        assert!(lane(&["on:rust", "run:integration"]).template(&templates).unwrap_err().contains("several"));
    }
}
