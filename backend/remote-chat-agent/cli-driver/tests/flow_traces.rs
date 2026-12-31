//! What the live sessions leave in the trace. A binary of its own, as `use_case::testing` asks.
use rca_cli_driver::application::roll_back_turns::RollBackTurns;
use rca_cli_driver::domain::{TurnRequest, Verdict};
use rca_cli_driver::infrastructure::sessions::Sessions;
use rca_cli_driver::testing::app_server;
use use_case::testing::Traced;

fn turn_of(driver: &str) -> TurnRequest {
    TurnRequest { thread_id: "t".into(), run_id: "r".into(), instance_id: driver.into(), model: None, cwd: ".".into(), prompt: "hello".into(), runtime_mode: "full-access".into(), interaction_mode: "default".into(), provider_events: false, goal_objective: None, resume_goal: false, goal_control: None, reasoning_effort: None, fast_mode: None, resume: None, tools: None }
}

#[tokio::test]
async fn given_traced_sessions_when_a_turn_is_run_and_each_action_asked_of_it_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the live sessions over a Codex that answers, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let (sessions, codex) = (Sessions::default(), app_server());

    // When a turn runs, one names no CLI, each action is asked, and turns are taken back where the CLI cannot start
    let running = sessions.turn("w", codex.clone(), turn_of("codex")).await;
    let refused = sessions.turn("w", codex.clone(), turn_of("nobody")).await;
    let _ = sessions.steer("no-such-thread", "go on").await;
    sessions.answer("t", "no-such-approval", Verdict::Decline);
    sessions.answer_input("t", "no-such-question", None);
    sessions.answer_form("t", "no-such-form", vec![]);
    sessions.interrupt("t");
    sessions.forget("t");
    codex.refuse_next("not found");
    let _ = sessions.roll_back(RollBackTurns { workspace: "w2".into(), linker: codex, cwd: ".".into(), thread: "t".into(), session: "s".into(), count: 1 }).await;

    // Then the turn ran and the other was refused, and each use case is in the trace under its own name, with how it ended
    assert_eq!((running.is_ok(), refused.err()), (true, Some("nobody has no live session".to_string())));
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AnswerApproval", vec!["ok"]),
        ("AnswerForm", vec!["ok"]),
        ("AnswerQuestion", vec!["ok"]),
        ("ForgetThread", vec!["ok"]),
        ("InterruptTurn", vec!["ok"]),
        ("RollBackTurns", vec!["error"]),
        ("RunTurn", vec!["ok", "error"]),
        ("SteerTurn", vec!["error"]),
    ]);
}
