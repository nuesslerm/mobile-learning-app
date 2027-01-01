//! The list of subscriptions we hold and the rules about models that go with it.
use rca_ladder::subscription::{subscriptions, Billing, Route};
use serde_json::Value;
use std::collections::HashSet;

#[test]
fn given_the_list_when_it_is_read_then_every_subscription_is_named_once_and_has_a_credential_in_the_secrets_registry() {
    // Given the shipped list and the secrets registry
    let held = subscriptions().subscriptions;
    let registry: Value = serde_json::from_str(include_str!("../../../../../clis/secrets/src/data/registry.json")).unwrap();
    let text = registry.to_string();

    // Then each name is used once
    let names: HashSet<&str> = held.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), held.len());

    // And each credential is an entry of the registry
    for s in &held {
        assert!(text.contains(&format!("\"envVar\":\"{}\"", s.env_var)), "{} is not in the secrets registry", s.env_var);
    }

    // And Claude and Codex are on, each on its own command line
    let route = |name: &str| held.iter().find(|s| s.name == name).map(|s| s.route);
    assert_eq!((route("claude-max"), route("codex")), (Some(Route::Claude), Some(Route::Codex)));
}

#[test]
fn given_a_dear_model_or_one_that_trains_on_prompts_when_a_ladder_asks_then_it_is_left_to_callers_that_name_it() {
    let list = subscriptions();
    for model in ["claude-opus-5-6", "claude-fable-5-2", "opencode-go/beam-contributor", "opencode-go/iceman-contributor-free"] {
        assert!(!list.automatic(model), "{model}");
    }
    for model in ["claude-haiku-5-5", "minimax/MiniMax-M4", "opencode-go/glm-5.4"] {
        assert!(list.automatic(model), "{model}");
    }
}

#[test]
fn given_a_claude_model_when_another_route_offers_it_then_it_may_run_only_on_the_claude_command_line() {
    let list = subscriptions();
    assert!(list.allowed_on(Route::Claude, "claude-haiku-5-5"));
    assert!(!list.allowed_on(Route::Opencode, "opencode-go/claude-haiku-5-5"));
    assert!(list.allowed_on(Route::Opencode, "opencode-go/glm-5.4"));
}

#[test]
fn given_two_ways_to_pay_when_they_are_ordered_then_the_flat_rate_comes_first() {
    assert!(Billing::FlatRate < Billing::PayPerUse);
}
