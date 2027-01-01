use crate::doubles::{FakeCommands, CommandsPort, FixedCatalogue, Midnight, Run};
use crate::harness::{get, service, Env, Options};
use axum::http::StatusCode;
use rca_service::infrastructure::model_tables::LookedUpModels;
use serde_json::{json, Value};
use std::sync::Arc;

/// The program a subscription is asked through: the shell it runs in takes the program's input first.
fn asked(run: &Run) -> &str {
    run.args.get(4).map_or("", String::as_str)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_subscriptions_of_which_one_is_signed_out_when_the_model_table_is_read_then_it_holds_what_the_others_offer_and_names_the_one_that_did_not_answer() {
    // Given opencode and claude that list their models, and a codex whose login ended
    let env = Env::new(&[]);
    let programs = FakeCommands::new();
    programs.answer(|run: &Run| match asked(run) {
        "opencode" => run.ok("opencode-go/deepseek-v4.1-flash\nopencode-go/not-in-the-catalogue\nminimax/MiniMax-M3\nkimi-code-plan-global/kimi-for-coding\n"),
        "claude" => run.ok("{\"type\":\"control_response\",\"response\":{\"response\":{\"models\":[{\"resolvedModel\":\"claude-haiku-5-5\"},{\"resolvedModel\":\"claude-opus-5-6\"}]}}}\n"),
        "codex" => run.fails("", "not signed in"),
        _ => None,
    });
    let kept = env.home.join("state/models.json");
    let looked_up = LookedUpModels::new(Box::new(FixedCatalogue), Arc::new(CommandsPort(programs.clone())), tokio::runtime::Handle::current(), kept.clone(), Arc::new(Midnight));
    let svc = service(&env, Options { models: Some(Arc::new(looked_up)), ..Options::default() });

    // When the table is read without the secret, then it is refused
    assert_eq!(svc.send(get("/runs/models")).await.status, StatusCode::UNAUTHORIZED);

    // When it is read with the secret
    let answer = svc.send(get("/runs/models").secret()).await;
    let table = answer.json();

    // Then every offered model is there, the cheaper one first and the one without a price last, and Opus only for a caller that names it
    assert_eq!(answer.status, StatusCode::OK);
    let rows: Vec<(&str, &str, bool)> = table["rows"].as_array().unwrap().iter().map(|r| (r["subscription"].as_str().unwrap(), r["model"].as_str().unwrap(), r["automatic"] == json!(true))).collect();
    assert_eq!(
        rows,
        [
            ("opencode-go", "opencode-go/deepseek-v4.1-flash", true),
            ("minimax", "minimax/MiniMax-M3", true),
            ("kimi", "kimi-code-plan-global/kimi-for-coding", true),
            ("claude-max", "anthropic/claude-haiku-5-5", true),
            ("claude-max", "anthropic/claude-opus-5-6", false),
            ("opencode-go", "opencode-go/not-in-the-catalogue", true),
        ]
    );
    let missed: Vec<&Value> = table["misses"].as_array().unwrap().iter().map(|m| &m["source"]).collect();
    assert_eq!(missed, [&json!("codex")]);

    // And a second reader is answered from what is known, while one that refreshes has the sources asked again
    programs.forget();
    svc.send(get("/runs/models").secret()).await;
    assert_eq!(programs.runs().len(), 0);
    svc.send(get("/runs/models?refresh=1").secret()).await;
    assert_eq!(programs.runs().iter().filter(|run| asked(run) == "opencode").count(), 1);
    assert!(kept.exists(), "a restart finds the last answer");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_logins_that_were_out_of_reach_when_the_service_first_asked_when_the_table_is_read_again_then_they_are_asked_at_once() {
    // Given a service that read the table before the executor with the logins was connected
    let env = Env::new(&[]);
    let programs = FakeCommands::new();
    let looked_up = LookedUpModels::new(Box::new(FixedCatalogue), Arc::new(CommandsPort(programs.clone())), tokio::runtime::Handle::current(), env.home.join("models.json"), Arc::new(Midnight));
    let svc = service(&env, Options { models: Some(Arc::new(looked_up)), ..Options::default() });
    let before = svc.send(get("/runs/models").secret()).await.json();
    assert_eq!(before["rows"], json!([]));

    // When the executor is there and the table is read again
    programs.answer(|run: &Run| (asked(run) == "opencode").then(|| run.ok("minimax/MiniMax-M3\n")).flatten());
    let after = svc.send(get("/runs/models").secret()).await.json();

    // Then it holds what the logins offer
    assert_eq!(after["rows"][0]["model"], json!("minimax/MiniMax-M3"));
}
