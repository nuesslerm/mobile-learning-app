exec_testkit::fake_entry!();

#[path = "integration/binaries.rs"]
mod binaries;

use agent_api_agent::{
    HistoryParams, HistoryResult, SubscribeParams, THREAD_HISTORY, THREAD_SUBSCRIBE,
};
use agent_api_client::{Client, Config, Subscribe};
use agent_api_proto::thread_topic;
use exec_testkit::{RcaExec, RcaService, Run, Script, ScriptedCli, TempRepo};
use serde_json::Value;
use std::time::Duration;
use conductor_serve::infrastructure::{rca::Rca, state::Store};
use conductor_serve::application::{
    mapper::{Mapped, Mapper},
    ports::{State, Write},
};
use conductor_serve::domain::{operation::Operation, wire::TurnIdentity};

#[test]
fn real_rca_keeps_chat_transcripts_separate_across_mapper_restart() {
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
    let service = RcaService::start(binaries::rca_service(), secret, &cli.path());
    let _executor = RcaExec::serve_on(binaries::rca_exec(), 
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
        attachment_paths: Vec::new(),
        model: None,
        config: None,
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
                    base: Some(&head),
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
        // Given a sibling chat in the same workspace.
        assert_eq!(
            mapper
                .handle(Operation::Chat {
                    id: "c-sibling",
                    workspace: "c-workspace",
                    driver: "codex",
                    model: None,
                })
                .unwrap(),
            Mapped::Forward
        );
        // When the user sends a prompt in the original chat.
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
        config: None,
        provider_events: false,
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
        include_created_at: None,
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
    // Then reopening the original chat retains its history and the sibling stays empty.
    assert_eq!(
        mapper
            .handle(Operation::History {
                chat: "c-sibling",
                limit: 10,
                offset: 0,
            })
            .unwrap(),
        Mapped::Reply(Value::Array(Vec::new()))
    );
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

#[test]
fn gateway_resumes_projected_turn_after_restart_without_starting_it_again() {
    use serde_json::json;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        process::{Child, Command, Stdio},
    };
    use tungstenite::{accept, connect, Message};

    struct Gateway {
        child: Child,
        address: String,
    }
    impl Drop for Gateway {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    let cli = ScriptedCli::install();
    let item = |method: &str, id: &str, text: &str| {
        (
            method.to_string(),
            json!({"threadId":"scripted-thread","turnId":"scripted-turn",
            "item":{"type":"agentMessage","id":id,"text":text,"phase":"final_answer"}}),
        )
    };
    let (m1_started, m1_open) = item("item/started", "m1", "");
    let (m1_completed, m1_close) = item("item/completed", "m1", "First reply.");
    let (m2_started, m2_open) = item("item/started", "m2", "");
    let (m2_completed, m2_close) = item("item/completed", "m2", "Second reply.");
    let run = Run::new().handshake().expect("thread/start").ok(json!({
        "thread":{"id":"scripted-thread","modelProvider":"openai"}, "model":"fixture-default"
    })).turn_begun("scripted-thread", "scripted-turn")
        .notify(&m1_started, m1_open)
        .notify("item/agentMessage/delta", json!({"threadId":"scripted-thread","turnId":"scripted-turn","itemId":"m1","delta":"First "}))
        .notify("item/agentMessage/delta", json!({"threadId":"scripted-thread","turnId":"scripted-turn","itemId":"m1","delta":"reply."}))
        .notify(&m1_completed, m1_close)
        .notify("thread/tokenUsage/updated", json!({"threadId":"scripted-thread","turnId":"scripted-turn","tokenUsage":{"total":{"inputTokens":10,"cachedInputTokens":2,"cacheWriteInputTokens":1,"outputTokens":6,"reasoningOutputTokens":3},"last":{"inputTokens":10,"cachedInputTokens":2,"cacheWriteInputTokens":1,"outputTokens":6,"reasoningOutputTokens":3}}}))
        .sleeping(2500)
        .notify(&m2_started, m2_open)
        .notify(&m2_completed, m2_close)
        .notify("thread/tokenUsage/updated", json!({"threadId":"scripted-thread","turnId":"scripted-turn","tokenUsage":{"total":{"inputTokens":21,"cachedInputTokens":4,"cacheWriteInputTokens":1,"outputTokens":13,"reasoningOutputTokens":5,"totalTokens":34},"last":{"inputTokens":11,"cachedInputTokens":2,"cacheWriteInputTokens":0,"outputTokens":7,"reasoningOutputTokens":2,"totalTokens":18},"modelContextWindow":100}}))
        .notify("account/rateLimits/updated", json!({"rateLimits":{"limitId":"codex","limitName":"Codex",
            "primary":{"usedPercent":24,"windowDurationMins":300,"resetsAt":1796126000},
            "secondary":{"usedPercent":68,"windowDurationMins":10080,"resetsAt":1796129000},
            "planType":"plus"}}))
        .turn_ended("scripted-thread", "scripted-turn", "completed");
    cli.script(
        "codex",
        &Script::default()
            .printing_version("codex-cli 0.157.0")
            .playing_app_server(vec![run.0]),
    );
    let repo = TempRepo::new();
    let head = repo.head();
    let dirs = tempfile::tempdir().unwrap();
    let worktrees = dirs.path().join("worktrees");
    std::fs::create_dir(&worktrees).unwrap();
    let secret = "conductor-fixture-only";
    let service = RcaService::start(binaries::rca_service(), secret, &cli.path());
    let _executor = RcaExec::serve_on(binaries::rca_exec(), 
        &service.url(),
        "fixture-repo",
        &repo,
        secret,
        &["--worktree-base", worktrees.to_str().unwrap()],
        &cli.path(),
    );
    let bearer = service.mint("Conductor loopback fixture");
    let native = TcpListener::bind("127.0.0.1:0").unwrap();
    let native_addr = native.local_addr().unwrap();
    let fixture = std::thread::spawn(move || {
        for _ in 0..2 {
            let (connection, _) = native.accept().unwrap();
            let mut ws = accept(connection).unwrap();
            while let Ok(message) = ws.read() {
                let Message::Text(text) = message else {
                    continue;
                };
                let invoke: Value = serde_json::from_str(&text).unwrap();
                let result = if invoke["cmd"] == "execute_shell_command" {
                    let issued = invoke["args"]["command"].as_str().unwrap();
                    assert!(issued.ends_with(invoke["args"]["resourceCommand"].as_str().unwrap()));
                    let output = Command::new("/bin/sh")
                        .args(["-c", issued])
                        .output()
                        .unwrap();
                    json!({"code":output.status.code(),"stderr":String::from_utf8_lossy(&output.stderr)})
                } else {
                    assert_eq!(invoke["cmd"], "plugin:sql|execute");
                    json!([1, 1])
                };
                ws.send(Message::Text(
                    json!({"type":"response","id":invoke["id"],"ok":true,"result":result})
                        .to_string()
                        .into(),
                ))
                .unwrap();
            }
        }
    });
    let state = dirs.path().join("mapper.sqlite");
    let start = || {
        let mut child = Command::new(env!("CARGO_BIN_EXE_conductor-serve"))
            .args([
                "serve",
                "--native",
                &native_addr.to_string(),
                "--rca",
                &service.addr().to_string(),
                "--project",
                "c-project",
                "--repository",
                "fixture-repo",
                "--state",
            ])
            .arg(&state)
            .env("CONDUCTOR_RCA_BEARER", &bearer)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut ready)
            .unwrap();
        let json: Value = serde_json::from_str(&ready).unwrap();
        Gateway {
            child,
            address: json["listen"].as_str().unwrap().into(),
        }
    };
    let connect_gateway = |gateway: &Gateway| {
        let (mut ws, _) = connect(format!("ws://{}/v1/events", gateway.address)).unwrap();
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = ws.get_mut() {
            stream
                .set_read_timeout(Some(Duration::from_secs(8)))
                .unwrap();
        }
        ws
    };
    macro_rules! read {
        ($socket:ident) => {{
            serde_json::from_str::<Value>(&$socket.read().unwrap().into_text().unwrap()).unwrap()
        }};
    }
    macro_rules! send {
        ($socket:ident, $value:expr) => {{
            $socket
                .send(Message::Text($value.to_string().into()))
                .unwrap()
        }};
    }
    let sql = |id, cmd, query, values| {
        json!({"type":"invoke","id":id,"cmd":cmd,
        "args":{"db":"sqlite:conductor.db","query":query,"values":values}})
    };
    let query = |id| {
        json!({"type":"invoke","id":id,"cmd":"rpc_to_sidecar","args":{"line":json!({
        "jsonrpc":"2.0","method":"query","params":{"type":"query","id":"c-chat","agentType":"codex","prompt":"Fixture prompt",
            "options":{"workspaceId":"c-workspace","turnId":"c-turn","userMessageId":"c-message","localControlToolsEnabled":true,"localMessageEnrichment":{"attachmentPaths":[".context/attachments/first/fixture note.txt",".context/attachments/second/fixture.png"]},"model":"gpt-5.6-sol","permissionMode":"plan","fastMode":true,"agentParams":{"modelReasoningEffort":"high","personality":"pragmatic","executablePath":"/fixture/agent"}}}
    }).to_string()}})
    };
    let notification = |frame: &Value| {
        frame["payload"]["line"]
            .as_str()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .unwrap_or(Value::Null)
    };
    let first = start();
    let mut socket = connect_gateway(&first);
    let create_workspace = |id, values| sql(id, "plugin:sql|execute", "INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path, archive_commit, sandbox_provider, creator_user_id, organization_id, permission_level, restricted, access_level, remote_file_sync_enabled, creator_client_id, workspace_template_id, is_computer_admin, last_activity_at, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, datetime('now'), datetime('now'))", values);
    send!(socket, create_workspace(1, json!(["c-workspace","c-workspace","c-project","checkout",null,null,"checkout",null,"initializing","inProgress",head,head,null,worktrees.join("checkout"),null,null,null,null,null,false,null,false,null,null,false,"2026-11-30T00:00:00Z"])));
    assert_eq!(read!(socket)["ok"], true);
    let script = dirs.path().join("conductor-script-fixture.sh");
    let invoke = |id, resource: &str| {
        json!({"type":"invoke","id":id,"cmd":"execute_shell_command","args":{
            "command":format!("export LANG=C; {resource}"),"resourceCommand":resource
        }})
    };
    let write_script = |base: &str| {
        format!(
            "cat > \"{}\" << 'CONDUCTOR_EOF_fixture'
set -e
cd \"{}\"
git worktree add '{}' -b 'checkout' '{}'
CONDUCTOR_EOF_fixture",
            script.display(),
            repo.path().display(),
            worktrees.join("checkout").display(),
            base
        )
    };
    let run_script = format!("/bin/sh \"{}\"", script.display());
    send!(socket, invoke(7, &write_script(&head)));
    assert_eq!(read!(socket)["result"]["code"], 0);
    send!(socket, invoke(8, &run_script));
    let setup = read!(socket);
    assert_eq!(setup["result"]["code"], 0, "{setup}");
    send!(socket, invoke(9, &write_script(&"f".repeat(40))));
    assert_eq!(read!(socket)["result"]["code"], 0);
    send!(socket, invoke(10, &run_script));
    assert_ne!(read!(socket)["result"]["code"], 0);
    // Stock Fork to new workspace creates the branch before inserting the workspace.
    repo.git(&["branch", "checkout-v2", "checkout"]);
    send!(socket, create_workspace(14,
        json!(["c-fork","c-fork","c-project","fork","Fork of checkout",null,"checkout-v2",null,"initializing","in-progress",null,head,null,worktrees.join("fork"),null,null,null,null,null,false,null,false,null,null,false,"2026-11-30T00:00:00Z"])));
    let fork = read!(socket);
    assert_eq!(fork["ok"], true, "{fork}");
    let fork_script = format!(
        "cat > \"{}\" << 'CONDUCTOR_EOF_fork'\nset -e\ncd \"{}\"\ngit worktree add '{}' 'checkout-v2'\nCONDUCTOR_EOF_fork",
        script.display(), repo.path().display(), worktrees.join("fork").display()
    );
    send!(socket, invoke(15, &fork_script));
    assert_eq!(read!(socket)["result"]["code"], 0);
    send!(socket, invoke(16, &run_script));
    assert_eq!(read!(socket)["result"]["code"], 0);
    assert_eq!(repo.git(&["-C", worktrees.join("fork").to_str().unwrap(), "rev-parse", "HEAD"]), head);
    assert_eq!(repo.git(&["worktree", "list", "--porcelain"]).matches("branch refs/heads/checkout-v2").count(), 1);
    send!(socket, sql(2, "plugin:sql|execute",
        "INSERT INTO sessions (id, workspace_id, status, claude_session_id, last_user_message_at, last_message_at, agent_type, model, acp_config, permission_mode, codex_thinking_level, agent_personality, fast_mode, claude_effort_level, feed_offset, created_at, updated_at)
         SELECT ?, ?, 'idle', NULL, NULL, NULL, ?, ?, ?, ?, ?, ?, ?, ?, -1, ?, ?
         WHERE ? OR EXISTS (SELECT 1 FROM workspaces WHERE local_id = ?)",
        json!(["c-chat","c-workspace","codex",null,null,"default","medium","default",0,"default","fixture-time","fixture-time",0,"c-workspace"])));
    assert_eq!(read!(socket)["ok"], true);
    // When the renderer renames the new chat using the captured SQL write.
    let mut rca = Client::connect(Config::new(
        service.url().replacen("http:", "ws:", 1),
        bearer.clone(),
    )).unwrap();
    let rename = |id| sql(
        id,
        "plugin:sql|execute",
        "UPDATE sessions SET title = ? WHERE id = ?",
        json!(["Fixture renamed chat", "c-chat"]),
    );
    let get = |client: &mut Client| {
        client.call(agent_api_agent::THREAD_GET, json!({"thread":"c-chat"})).unwrap()["thread"].clone()
    };
    let original = get(&mut rca);
    send!(socket, rename(11));
    assert_eq!(read!(socket), json!({"type":"response","id":11,"ok":true,"result":[1,1]}));
    let renamed = get(&mut rca);
    assert_eq!(renamed["id"], original["id"]);
    assert_eq!(renamed["workspace"], original["workspace"]);
    assert_eq!(renamed["title"], "Fixture renamed chat");

    // Then retrying the native write returns the same title without another RCA event.
    send!(socket, rename(12));
    assert_eq!(read!(socket)["ok"], true);
    assert_eq!(get(&mut rca), renamed);
    std::fs::write(worktrees.join("checkout/before.txt"), "already present").unwrap();
    send!(socket, query(3));
    assert_eq!(
        read!(socket),
        json!({"type":"response","id":3,"ok":true,"result":null})
    );
    let first_event = notification(&read!(socket));
    assert_eq!(first_event["params"]["event"]["type"], "userMessage");
    assert_eq!(first_event["params"]["event"]["id"], "c-message");
    let config = &first_event["params"]["event"]["config"];
    assert_eq!(config["localControlToolsEnabled"], true);
    assert_eq!(config["thinkingLevel"], "high");
    assert_eq!(config["personality"], "pragmatic");
    assert!(config.get("executablePath").is_none());
    let thread = notification(&read!(socket));
    let opened = &thread["params"]["event"]["rawPayload"]["event"];
    assert_eq!(opened["type"], "thread.started");
    assert_eq!(opened["thread_id"], "scripted-thread");
    let started = notification(&read!(socket));
    assert_eq!(
        started["params"]["event"]["rawPayload"]["event"]["type"],
        "turn.started"
    );
    let first_item = notification(&read!(socket));
    let began = &first_item["params"]["event"]["rawPayload"]["event"];
    assert_eq!(began["type"], "item.started");
    assert_eq!(began["item"]["id"], "m1");
    let first_result = notification(&read!(socket));
    let ended = &first_result["params"]["event"]["rawPayload"]["event"];
    assert_eq!(ended["type"], "item.completed");
    assert_eq!(ended["item"]["id"], "m1");
    assert_eq!(ended["item"]["text"], "First reply.");
    let checkpoint = notification(&read!(socket));
    let started_checkpoint = &checkpoint["params"]["event"];
    assert_eq!(started_checkpoint["type"], "checkpointCreated");
    assert_eq!(started_checkpoint["checkpointType"], "start");
    let start_ref = started_checkpoint["refPath"].as_str().unwrap();
    assert_eq!(started_checkpoint["checkpointId"], "session-c-chat-turn-c-turn-start");
    assert_eq!(start_ref, "refs/conductor-checkpoints/session-c-chat-turn-c-turn-start");
    assert_eq!(
        repo.git(&["show", &format!("{start_ref}:before.txt")]),
        "already present"
    );
    std::fs::write(worktrees.join("checkout/after.txt"), "added by the fixture").unwrap();
    let delivered: u64 = started_checkpoint["eventId"]
        .as_str()
        .unwrap()
        .strip_prefix("c-turn:")
        .unwrap()
        .parse()
        .unwrap();
    let storage = Store::open(&state).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    while storage.cursor("c-chat").unwrap() < delivered {
        assert!(
            std::time::Instant::now() < deadline,
            "gateway did not persist its delivery cursor"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(socket);
    drop(first);

    let second = start();
    let mut socket = connect_gateway(&second);
    let second_item = notification(&read!(socket));
    let began = &second_item["params"]["event"]["rawPayload"]["event"];
    assert_eq!(began["type"], "item.started");
    assert_eq!(began["item"]["id"], "m2");
    let second_result = notification(&read!(socket));
    let ended = &second_result["params"]["event"]["rawPayload"]["event"];
    assert_eq!(ended["type"], "item.completed");
    assert_eq!(ended["item"]["id"], "m2");
    assert_eq!(ended["item"]["text"], "Second reply.");
    let completed = notification(&read!(socket));
    assert_eq!(
        completed["params"]["event"]["rawPayload"]["event"]["type"],
        "turn.completed"
    );
    let completion = &completed["params"]["event"]["rawPayload"];
    assert_eq!(completion["thread_id"], "scripted-thread");
    assert_eq!(
        completion["event"]["usage"],
        json!({
            "input_tokens":21, "cached_input_tokens":4, "cache_write_input_tokens":1,
            "output_tokens":13, "reasoning_output_tokens":5,
        })
    );
    assert_eq!(
        completion["event"]["conductor_sdk_metadata"]["modelProvider"],
        "openai"
    );
    assert_eq!(
        completion["event"]["conductor_sdk_metadata"]["reasoningEffort"],
        "high"
    );
    assert_eq!(
        completion["event"]["conductor_sdk_metadata"]["model"],
        "gpt-5.6-sol"
    );
    let checkpoint = notification(&read!(socket));
    let ended_checkpoint = &checkpoint["params"]["event"];
    assert_eq!(ended_checkpoint["checkpointType"], "end");
    let end_ref = ended_checkpoint["refPath"].as_str().unwrap();
    assert_eq!(ended_checkpoint["checkpointId"], "session-c-chat-turn-c-turn-end");
    assert_eq!(end_ref, "refs/conductor-checkpoints/session-c-chat-turn-c-turn-end");
    let canonical = repo.git(&["for-each-ref", "--format=%(objectname)", "refs/rca/checkpoints/c-chat"]);
    let ids: Vec<_> = canonical.lines().collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&repo.git(&["rev-parse", start_ref]).as_str()));
    assert!(ids.contains(&repo.git(&["rev-parse", end_ref]).as_str()));
    let snapshot = repo.git(&["show", "-s", "--format=%B", end_ref]);
    let index = repo.git(&["-C", worktrees.join("checkout").to_str().unwrap(), "write-tree"]);
    let tree = repo.git(&["rev-parse", &format!("{end_ref}^{{tree}}")]);
    for trailer in [format!("head {head}"), format!("index-tree {index}"), format!("worktree-tree {tree}")] {
        assert!(snapshot.lines().any(|line| line == trailer), "{snapshot}");
    }
    assert_ne!(start_ref, end_ref);
    assert_eq!(
        repo.git(&["show", &format!("{end_ref}:after.txt")]),
        "added by the fixture"
    );
    let changed = ended_checkpoint["diff"].as_array().unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["path"], "after.txt");
    let idle_state = notification(&read!(socket));
    assert_eq!(idle_state, json!({
        "jsonrpc":"2.0","method":"sessionStateNotification",
        "params":{"type":"session_state_notification","id":"c-chat","updatedLiveState":{"status":"idle"}}
    }));
    let idle_status = notification(&read!(socket));
    assert_eq!(idle_status, json!({
        "jsonrpc":"2.0","method":"sessionStatusNotification",
        "params":{"type":"session_status_notification","id":"c-chat","agentType":"codex","status":"idle"}
    }));
    let usage_request = json!({"jsonrpc":"2.0","id":42,"method":"contextUsage",
        "params":{"type":"context_usage","id":"c-chat","agentType":"codex"}});
    send!(socket, json!({"type":"invoke","id":42,"cmd":"rpc_to_sidecar",
        "args":{"line":usage_request.to_string()}}));
    assert_eq!(read!(socket), json!({"type":"response","id":42,"ok":true,"result":null}));
    let usage_reply = notification(&read!(socket));
    assert_eq!(usage_reply["id"], 42);
    let usage = &usage_reply["result"]["contextUsageData"];
    assert_eq!(usage["totalTokens"], 18);
    assert_eq!(usage["modelContextWindow"], 100);
    assert_eq!(usage["percentUsed"], 18.0);
    assert_eq!(usage["rateLimits"]["primary"]["usedPercent"], 24);
    assert_eq!(usage["rateLimits"]["secondary"]["usedPercent"], 68);
    send!(socket, query(4));
    assert_eq!(
        read!(socket),
        json!({"type":"response","id":4,"ok":true,"result":null})
    );
    send!(
        socket,
        sql(
            5,
            "plugin:sql|select",
            "SELECT id, sdk_message_id, last_assistant_message_id, session_id, role, content, created_at, turn_id, sent_at, full_message, cancelled_at, model, is_resumable_message, queue_order, sender_id, sender_session_id, sender_api_key_name, sender_source, rowid AS transcript_rowid FROM session_messages WHERE session_id = ? AND sent_at IS NOT NULL ORDER BY sent_at, rowid LIMIT ? OFFSET ?",
            json!(["c-chat", 50, 0]),
        )
    );
    let history = read!(socket);
    assert_eq!(history["ok"], true);
    let rows = history["result"].as_array().unwrap();
    assert_eq!(rows[0]["content"], "Fixture prompt");
    assert_eq!(rows[0]["id"], "c-message");
    assert_eq!(rows[0]["turn_id"], "c-turn");
    // The pinned desktop stores system, item and result rows for the provider turn.
    assert_eq!(rows.len(), 5);
    assert!(rows.iter().all(|row| row["turn_id"] == "c-turn"
        && row["session_id"] == "c-chat"
        && row["created_at"].as_str().is_some()
        && row["created_at"] == row["sent_at"]));
    let assistant: Vec<Value> = rows[1..]
        .iter()
        .map(|row| {
            assert_eq!(row["role"], "assistant");
            assert_eq!(row["is_resumable_message"], 0);
            serde_json::from_str(row["content"].as_str().unwrap()).unwrap()
        })
        .collect();
    assert_eq!(
        assistant
            .iter()
            .map(|row| row["type"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["system", "assistant", "assistant", "result"]
    );
    assert!(assistant
        .iter()
        .all(|row| row["session_id"] == "scripted-thread"));
    assert_eq!(
        assistant[1]["message"]["content"][0]["text"],
        "First reply."
    );
    assert_eq!(
        assistant[2]["message"]["content"][0]["text"],
        "Second reply."
    );
    assert_eq!(
        assistant[3]["usage"],
        json!({"input_tokens":21,"output_tokens":13,"cache_read_input_tokens":4})
    );
    assert_eq!(
        assistant[3]["conductor_sdk_metadata"],
        completion["event"]["conductor_sdk_metadata"]
    );
    send!(
        socket,
        sql(
            6,
            "plugin:sql|select",
            "SELECT id, sdk_message_id, last_assistant_message_id, session_id, role, content, created_at, turn_id, sent_at, full_message, cancelled_at, model, is_resumable_message, queue_order, sender_id, sender_session_id, sender_api_key_name, sender_source, rowid AS transcript_rowid FROM session_messages WHERE session_id = ? AND sent_at IS NOT NULL ORDER BY sent_at, rowid LIMIT ? OFFSET ?",
            json!(["c-chat", 2, 2]),
        )
    );
    let page = read!(socket);
    assert_eq!(page["result"].as_array().unwrap(), &rows[2..4]);
    let persisted = Store::open(&state).unwrap();
    assert_eq!(
        persisted
            .turn_presentation("c-turn")
            .unwrap()
            .config
            .as_ref(),
        Some(config)
    );
    assert!(persisted.cursor("c-chat").unwrap() > delivered);
    assert!(persisted.tracks().unwrap().is_empty());
    assert_eq!(get(&mut rca)["title"], "Fixture renamed chat");
    assert_eq!(
        persisted
            .result(Write::Workspace, "c-workspace")
            .unwrap()
            .unwrap()["head"],
        head
    );
    assert_eq!(
        persisted.result(Write::Chat, "c-chat").unwrap().unwrap()["thread"]["id"],
        "c-chat"
    );
    let call_log = cli.app_server_log("codex");
    let started = call_log
        .iter()
        .find(|entry| entry.message["method"] == "turn/start")
        .unwrap();
    let params = &started.message["params"];
    assert_eq!(params["effort"], "high");
    assert_eq!(params["collaborationMode"], json!({
        "mode": "plan",
        "settings": {"model":"gpt-5.6-sol","reasoning_effort":"high","developer_instructions":null}
    }));
    assert_eq!(params["sandboxPolicy"]["type"], "readOnly");
    assert_eq!(params["serviceTier"], "fast");
    assert_eq!(params["input"][0]["text"],
        "Fixture prompt\n\nFiles attached to this message, in the workspace:\n- .context/attachments/first/fixture note.txt\n- .context/attachments/second/fixture.png"
    );
    assert_eq!(
        cli.app_server_log("codex")
            .iter()
            .filter(|entry| entry.message["method"] == "turn/start")
            .count(),
        1
    );
    drop(socket);
    drop(second);
    fixture.join().unwrap();
}
