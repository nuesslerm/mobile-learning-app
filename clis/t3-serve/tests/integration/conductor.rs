use agent_api_agent::{
    HistoryParams, HistoryResult, SubscribeParams, THREAD_HISTORY, THREAD_SUBSCRIBE,
};
use agent_api_client::{Client, Config, Subscribe};
use agent_api_proto::thread_topic;
use exec_testkit::{RcaExec, RcaService, Run, Script, ScriptedCli, TempRepo};
use serde_json::Value;
use std::time::Duration;
use t3_serve::conductor::adapters::{rca::Rca, state::Store};
use t3_serve::conductor::application::{
    mapper::{Mapped, Mapper},
    ports::{State, Write},
};
use t3_serve::conductor::domain::{operation::Operation, wire::TurnIdentity};

#[test]
fn real_rca_retains_worktree_and_chat_ids_and_starts_one_turn_across_mapper_restart() {
    let cli = ScriptedCli::install();
    let agent = Run::new()
        .handshake()
        .thread_start("scripted-thread")
        .turn_saying("scripted-thread", "scripted-turn", "Fixture answer");
    cli.script(
        "codex",
        &Script::default()
            .printing_version("codex-cli 0.157.0")
            .playing_app_server(vec![agent.0]),
    );
    let repo = TempRepo::new();
    let head = repo.head();
    let dirs = tempfile::tempdir().unwrap();
    let worktrees = dirs.path().join("worktrees");
    std::fs::create_dir(&worktrees).unwrap();
    let secret = "conductor-fixture-only";
    let service = RcaService::start(secret, &cli.path());
    let _executor = RcaExec::serve_on(
        &service.url(),
        "fixture-repo",
        &repo,
        secret,
        &["--worktree-base", worktrees.to_str().unwrap()],
        &cli.path(),
    );
    let config = Config::new(
        service.url().replacen("http:", "ws:", 1),
        service.mint("conductor fixture"),
    );
    let mut rca = Rca(Client::connect(config.clone()).unwrap());
    let state_path = dirs.path().join("state.sqlite");
    let mut store = Store::open(&state_path).unwrap();
    let turn = || Operation::Turn {
        chat: "c-chat".into(),
        workspace: "c-workspace".into(),
        turn: "c-turn".into(),
        user_message: "c-message".into(),
        driver: "codex".into(),
        prompt: "Fixture prompt".into(),
        model: None,
    };

    let first = {
        let mut mapper = Mapper {
            agent: &mut rca,
            state: &mut store,
            project: "c-project",
            repository: "fixture-repo",
        };
        assert_eq!(
            mapper
                .handle(Operation::Workspace {
                    id: "c-workspace",
                    project: "c-project",
                    name: "fixture-checkout",
                    branch: "fixture-checkout",
                    base: &head,
                    path: "/fixture/checkout"
                })
                .unwrap(),
            Mapped::Forward
        );
        assert_eq!(
            mapper
                .handle(Operation::Chat {
                    id: "c-chat",
                    workspace: "c-workspace",
                    driver: "codex",
                    model: None
                })
                .unwrap(),
            Mapped::Forward
        );
        mapper.handle(turn()).unwrap()
    };
    let Mapped::Turn { thread, .. } = &first else {
        panic!("expected a mapped turn")
    };
    let workspace = store
        .result(Write::Workspace, "c-workspace")
        .unwrap()
        .unwrap();
    assert_eq!(workspace["head"], head);
    assert!(worktrees.join("fixture-checkout").join(".git").is_file());
    assert_eq!(
        store.result(Write::Chat, "c-chat").unwrap().unwrap()["thread"]["id"],
        thread.as_str()
    );
    drop(store);

    let mut store = Store::open(&state_path).unwrap();
    assert_eq!(
        Mapper {
            agent: &mut rca,
            state: &mut store,
            project: "c-project",
            repository: "fixture-repo"
        }
        .handle(turn())
        .unwrap(),
        first
    );
    let connect = |after| {
        let mut subscriber = Client::connect(config.clone()).unwrap();
        let params = SubscribeParams {
            thread: thread.clone(),
            after_seq: after,
        };
        subscriber
            .subscribe(Subscribe::new(
                thread_topic(thread),
                THREAD_SUBSCRIBE,
                params.to_value(),
                "after_seq",
            ))
            .unwrap();
        subscriber
    };
    let first_event = connect(store.cursor("c-chat").unwrap())
        .next_event(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    store.acknowledge("c-chat", first_event.seq).unwrap();
    drop(store);
    let mut store = Store::open(&state_path).unwrap();
    assert_eq!(store.cursor("c-chat").unwrap(), first_event.seq);
    let mut resumed = connect(store.cursor("c-chat").unwrap());
    let identity = TurnIdentity {
        chat: "c-chat",
        turn: "c-turn",
        user_message: "c-message",
    };
    let mut projected = Vec::new();
    let mut events = Vec::new();
    loop {
        let event = resumed
            .next_event(Duration::from_secs(10))
            .unwrap()
            .expect("next turn event");
        let finished = event.kind == "turn.finished";
        if let Some(message) = identity.project(&event).unwrap() {
            let rpc: Value =
                serde_json::from_str(message["payload"]["line"].as_str().unwrap()).unwrap();
            assert_eq!(message["event"], "rpc_from_sidecar");
            assert_eq!(rpc["params"]["id"], "c-chat");
            assert_eq!(rpc["params"]["event"]["turnId"], "c-turn");
            projected.push(rpc);
        }
        store.acknowledge("c-chat", event.seq).unwrap();
        events.push(event);
        if finished {
            break;
        }
    }
    let params = HistoryParams {
        thread: thread.clone(),
        after_seq: first_event.seq,
        limit: None,
    };
    let result = resumed.call(THREAD_HISTORY, params.to_value()).unwrap();
    let history: HistoryResult = serde_json::from_value(result).unwrap();
    assert_eq!(events, history.events().unwrap());
    assert_eq!(store.cursor("c-chat").unwrap(), events.last().unwrap().seq);
    assert!(projected
        .iter()
        .any(
            |rpc| rpc["params"]["event"]["rawPayload"]["event"]["item"]["text"] == "Fixture answer"
        ));
    let mut mapper = Mapper {
        agent: &mut rca,
        state: &mut store,
        project: "c-project",
        repository: "fixture-repo",
    };
    let Mapped::Reply(Value::Array(rows)) = mapper
        .handle(Operation::History {
            chat: "c-chat",
            limit: 10,
            offset: 0,
        })
        .unwrap()
    else {
        panic!("expected Conductor transcript rows")
    };
    assert_eq!(rows[0]["content"], "Fixture prompt");
    let answer: Value = serde_json::from_str(rows[1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(answer["message"]["content"][0]["text"], "Fixture answer");
    assert_eq!(
        cli.app_server_log("codex")
            .iter()
            .filter(|entry| entry.message["method"] == "turn/start")
            .count(),
        1
    );
}
