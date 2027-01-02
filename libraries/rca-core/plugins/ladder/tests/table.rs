//! The model table: ranking, qualification and the models no ladder picks.
use rca_ladder::ladder::{next_rung, resolve_ladder};
use rca_ladder::subscription::subscriptions;
use rca_ladder::table::{Catalogue, Facts, ModelTable, Offers, Passed, Price, JOB_TYPES};
use std::collections::HashSet;

const JOB: &str = "judge:text";

fn offers(list: &[(&str, &[&str])]) -> Offers {
    list.iter().map(|(s, models)| (s.to_string(), models.iter().map(|m| m.to_string()).collect())).collect()
}

fn catalogue(list: &[(&str, f64, f64)]) -> Catalogue {
    let facts = |input, output| Facts { image: true, tools: true, context: 200_000, price: Some(Price { input, output, cache_read: None }) };
    list.iter().map(|(id, input, output)| (id.to_string(), facts(*input, *output))).collect()
}

fn passed(models: &[&str]) -> Passed {
    models.iter().map(|m| (m.to_string(), [JOB.to_string()].into())).collect()
}

#[test]
fn given_models_that_passed_when_the_ladder_is_built_then_the_cheapest_runs_first_and_an_unpriced_one_last() {
    // Given three subscriptions whose models passed, one of them unknown to the catalogue
    let held = subscriptions();
    let offered = offers(&[("minimax", &["MiniMax-M4", "MiniMax-New"]), ("codex", &["gpt-6-luna"]), ("opencode-go", &["glm-5.4"])]);
    let known = catalogue(&[("minimax/MiniMax-M4", 0.8, 3.1), ("openai/gpt-6-luna", 0.1, 0.5), ("opencode-go/glm-5.4", 1.4, 4.4)]);
    let ok = passed(&["minimax/MiniMax-M4", "minimax/MiniMax-New", "openai/gpt-6-luna", "opencode-go/glm-5.4"]);

    // When the table gives its ladders
    let ladders = ModelTable::build(&held, &offered, &known, &ok).ladders(&held);

    // Then they are in price order
    let order = ["openai/gpt-6-luna", "minimax/MiniMax-M4", "opencode-go/glm-5.4", "minimax/MiniMax-New"];
    assert_eq!(resolve_ladder(JOB, &ladders, &HashSet::new(), None, None), order);

    // And a subscription that is cooling down is left out, as before
    assert_eq!(resolve_ladder(JOB, &ladders, &HashSet::from(["minimax".to_string()]), None, None), ["openai/gpt-6-luna", "opencode-go/glm-5.4"]);

    // And two equal failures in a row skip to a dearer model
    let ladder: Vec<String> = order.iter().map(|m| m.to_string()).collect();
    assert_eq!(next_rung(&ladders, &ladder, 0, "bad-output", Some("bad-output")), (1, true));
}

#[test]
fn given_a_model_that_has_not_passed_when_the_ladder_is_built_then_it_is_in_the_table_and_in_no_ladder() {
    let held = subscriptions();
    let table = ModelTable::build(&held, &offers(&[("minimax", &["MiniMax-M4"])]), &Catalogue::new(), &Passed::new());
    assert_eq!(table.rows.len(), 1);
    let ladders = table.ladders(&held);
    for job in JOB_TYPES {
        assert!(ladders.ladders[job].is_empty(), "{job}");
    }
}

#[test]
fn given_models_nobody_may_pick_automatically_when_the_ladder_is_built_then_they_stay_out_and_still_run_when_named() {
    // Given Opus on its own command line, a model that trains on prompts, and a Claude model another subscription offers, all passed
    let held = subscriptions();
    let offered = offers(&[("claude-max", &["claude-opus-5-5", "claude-haiku-5-5"]), ("opencode-go", &["beam-contributor", "claude-haiku-5-5"])]);
    let ok = passed(&["anthropic/claude-opus-5-5", "anthropic/claude-haiku-5-5", "opencode-go/beam-contributor", "opencode-go/claude-haiku-5-5"]);

    // When the table gives its ladders
    let table = ModelTable::build(&held, &offered, &Catalogue::new(), &ok);
    let ladders = table.ladders(&held);

    // Then only Haiku on the Claude command line is picked
    assert_eq!(ladders.ladders[JOB], ["anthropic/claude-haiku-5-5"]);

    // And a caller that names Opus gets it
    let pins = vec!["anthropic/claude-opus-5-5".to_string()];
    assert_eq!(resolve_ladder(JOB, &ladders, &HashSet::new(), None, Some(&pins)), pins);

    // And the other subscription's Claude model is not in the table at all
    assert!(!table.rows.iter().any(|r| r.model == "opencode-go/claude-haiku-5-5"));
}
