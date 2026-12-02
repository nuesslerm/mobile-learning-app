//! The drivers' models and modes: the one place that knows them. A driver whose models the CLI decides (opencode) lists one entry that
//! stands for the CLI's own default.
use agent_api_catalog::{Choice, Model, ModelsResult};
use std::collections::HashSet;

pub(crate) fn configured_opencode_models(raw: Option<&str>) -> Vec<Model> {
    let mut seen = HashSet::new();
    raw.unwrap_or_default().split(',').map(str::trim).filter_map(|id| {
        let (provider, name) = id.split_once('/')?;
        if provider.is_empty() || name.is_empty() || id.contains(char::is_whitespace) || !seen.insert(id) {
            return None;
        }
        Some(model(id, name, None, false))
    }).collect()
}

fn choice(value: &str, label: &str, description: &str) -> Choice {
    Choice { value: value.into(), label: label.into(), description: Some(description.into()) }
}

fn model(id: &str, label: &str, description: Option<&str>, is_default: bool) -> Model {
    Model { id: id.into(), label: label.into(), description: description.map(str::to_string), is_default, default_effort: None, efforts: Vec::new() }
}

fn models(driver: &str) -> Vec<Model> {
    match driver {
        "claudeAgent" => vec![
            model("sonnet", "Sonnet", Some("Fast and capable for most work"), true),
            model("opus", "Opus", Some("The most capable"), false),
            model("haiku", "Haiku", Some("The fastest"), false),
        ],
        "codex" => vec![
            model("gpt-6.1-sol", "GPT-6.1 Sol", None, true),
            model("gpt-5.6-sol", "GPT-5.6 Sol", None, false),
        ],
        _ => vec![model("default", "Default", Some("The model opencode is configured with"), true)],
    }
}

/// The modes and models `turn.start` takes for `driver` (one of `agent_api_catalog::DRIVERS`).
pub fn for_driver(driver: &str) -> ModelsResult {
    ModelsResult {
        driver: driver.into(),
        models: models(driver),
        runtime_modes: vec![
            choice("approval-required", "Ask before changes", "Every edit and command waits for approval"),
            choice("auto-accept-edits", "Accept edits", "Edits go through, commands wait for approval"),
            choice("full-access", "Full access", "Edits and commands run without asking"),
        ],
        default_runtime_mode: "full-access".into(),
        interaction_modes: vec![choice("default", "Build", "Make the changes asked for"), choice("plan", "Plan", "Read only: propose a plan, change nothing")],
        default_interaction_mode: "default".into(),
    }
}

/// The executable each driver runs.
pub fn program(driver: &str) -> &'static str {
    match driver {
        "claudeAgent" => "claude",
        "codex" => "codex",
        _ => "opencode",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_each_driver_when_its_program_is_asked_then_the_agent_cli_is_named_and_the_rest_fall_back_to_opencode() {
        assert_eq!((program("claudeAgent"), program("codex"), program("anything")), ("claude", "codex", "opencode"));
    }

    #[test]
    fn given_the_claude_driver_when_its_catalog_is_asked_then_exactly_one_model_is_the_default_and_full_access_is_the_default_mode() {
        let catalog = for_driver("claudeAgent");
        assert_eq!(catalog.models.iter().filter(|m| m.is_default).count(), 1);
        assert_eq!((catalog.default_runtime_mode.as_str(), catalog.default_interaction_mode.as_str()), ("full-access", "default"));
    }

    #[test]
    fn given_a_driver_with_no_listed_models_when_its_catalog_is_asked_then_one_default_entry_stands_for_the_cli_choice() {
        let catalog = for_driver("opencode");
        assert_eq!(catalog.models.len(), 1);
        assert_eq!(catalog.models[0].id, "default");
    }

    #[test]
    fn given_an_opencode_model_list_when_it_is_configured_then_blank_malformed_and_duplicate_entries_are_dropped() {
        let ids: Vec<String> = configured_opencode_models(Some("a/b, a/b, nope, /x, c/ , d/e f, g/h")).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["a/b", "g/h"]);
    }
}
