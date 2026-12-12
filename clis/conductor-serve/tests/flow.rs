mod mapping {
    use agent_api_proto::Method;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use conductor_serve::application::{
        mapper::{Mapped, Mapper},
        ports::{Agent, Claim, HistoryIdentity, State, Write},
    };
    use conductor_serve::domain::operation::Operation;

    #[derive(Default)]
    struct FakeAgent {
        calls: Vec<(String, Value)>,
        lost_turn_reply: bool,
        history: Value,
    }

    impl Agent for FakeAgent {
        fn call(&mut self, method: Method, params: Value) -> Result<Value, String> {
            let sibling = params["thread"] == "sibling";
            self.calls.push((method.name().into(), params));
            match method.name() {
                "worktree.create" => Ok(json!({"workspace":"rca-workspace","path":"/fixture/checkout"})),
                "thread.history" => Ok(self.history.clone()),
                "thread.create" if sibling => Ok(json!({"thread":{"id":"rca-sibling"}})),
                "thread.create" => Ok(json!({"thread":{"id":"rca-chat"}})),
                "thread.rollback" => Ok(json!({"dropped":["drop"]})),
                "turn.interrupt" => Ok(json!({"thread":"rca-chat","turn":"rca-turn"})),
                "turn.steer" => Ok(json!({"thread":"rca-chat","turn":"rca-turn","seq":5})),
                "input.answer" => Ok(json!({"seq":6,"thread":"rca-chat","request":"question"})),
                "approval.answer" => Ok(json!({"seq":6,"thread":"rca-chat","approval":"approval","decision":"decline"})),
                "turn.start" if self.lost_turn_reply => Err("socket dropped after write".into()),
                "turn.start" => Ok(json!({"thread":"rca-chat","turn":"rca-turn"})),
                other => panic!("unexpected method {other}"),
            }
        }
    }

    #[derive(Default)]
    struct Memory {
        writes: HashMap<(Write, String), (Value, Option<Value>)>,
        turns: Vec<&'static str>,
    }

    impl State for Memory {
        fn claim(&mut self, kind: Write, id: &str, request: &Value) -> Result<Claim, String> {
            use std::collections::hash_map::Entry;
            Ok(match self.writes.entry((kind, id.into())) {
                Entry::Vacant(entry) => {
                    entry.insert((request.clone(), None));
                    Claim::Acquired
                }
                Entry::Occupied(entry) if &entry.get().0 != request => Claim::Conflict,
                Entry::Occupied(entry) => entry
                    .get()
                    .1
                    .clone()
                    .map_or(Claim::Pending, Claim::Completed),
            })
        }

        fn complete(
            &mut self,
            kind: Write,
            id: &str,
            result: &Value,
            _context: &Value,
        ) -> Result<(), String> {
            self.writes.get_mut(&(kind, id.into())).expect("claimed").1 = Some(result.clone());
            Ok(())
        }

        fn result(&self, kind: Write, id: &str) -> Result<Option<Value>, String> {
            Ok(self
                .writes
                .get(&(kind, id.into()))
                .and_then(|(_, result)| result.clone()))
        }

        fn request_target(&self, id: i64) -> Result<Option<conductor_serve::application::ports::RequestTarget>, String> {
            Ok(match id {
                -1 => Some(conductor_serve::application::ports::RequestTarget {
                    thread: "rca-chat".into(), request: "approval".into(), pending: true, question: false, plan: false, question_count: None,
                }),
                -3 => Some(conductor_serve::application::ports::RequestTarget {
                    thread: "rca-chat".into(), request: "question".into(), pending: true, question: true, plan: false, question_count: Some(2),
                }),
                _ => None,
            })
        }

        fn active_turn(&self, chat: &str, thread: &str) -> Result<Option<String>, String> {
            Ok((chat == "chat" && thread == "rca-chat").then(|| "rca-turn".into()))
        }

        fn history_identities(&self, _: &str) -> Result<HashMap<String, HistoryIdentity>, String> {
            Ok(self.turns.iter().map(|&turn| (turn.into(), HistoryIdentity {
                turn: turn.into(),
                user_message: format!("{turn}-prompt"),
                provider_config: Some(json!({})),
            })).collect())
        }
    }

    fn create(mapper: &mut Mapper<'_>) {
        assert_eq!(
            mapper.handle(Operation::Workspace {
                id: "workspace",
                project: "project",
                name: "checkout",
                branch: "checkout/abcde",
                base: Some("fixture-target"),
                path: "/fixture/checkout",
            }),
            Ok(Mapped::Forward)
        );
        assert_eq!(
            mapper.handle(Operation::Chat {
                id: "chat",
                workspace: "workspace",
                driver: "codex",
                model: None
            }),
            Ok(Mapped::Forward)
        );
    }

    fn turn(prompt: &str) -> Operation<'static> {
        Operation::Turn {
            chat: "chat".into(),
            workspace: "workspace".into(),
            turn: "turn".into(),
            user_message: "prompt".into(),
            driver: "codex".into(),
            prompt: prompt.into(),
            attachment_paths: Vec::new(),
            model: None,
            config: None,
        }
    }

    #[test]
    fn given_a_mapped_turn_when_stopping_twice_then_rca_interrupts_only_that_turn_once() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        create(&mut mapper);
        assert!(matches!(mapper.handle(turn("wait")), Ok(Mapped::Turn { .. })));
        let cancel = |mapper: &mut Mapper<'_>, chat: &str, turn: &str| {
            let line = json!({"jsonrpc":"2.0","method":"cancel","params":{
                "type":"cancel","id":chat,"agentType":"codex","turnId":turn,"expectsTerminalResponse":true
            }});
            let frame = json!({
                "type":"invoke","id":12,"cmd":"rpc_to_sidecar","args":{"line":line.to_string()}
            });
            mapper.handle(conductor_serve::domain::operation::classify(&frame).unwrap())
        };
        assert_eq!(cancel(&mut mapper, "native-chat", "native-turn"), Ok(Mapped::Forward));
        assert!(cancel(&mut mapper, "chat", "another-turn").is_err());
        assert_eq!(mapper.handle(Operation::Chat {
            id: "sibling", workspace: "workspace", driver: "codex", model: None,
        }), Ok(Mapped::Forward));
        assert!(cancel(&mut mapper, "sibling", "turn").is_err());
        for _ in 0..2 {
            assert_eq!(cancel(&mut mapper, "chat", "turn"), Ok(Mapped::Reply(Value::Null)));
        }
        let stops: Vec<_> = agent.calls.iter().filter(|(method, _)| method == "turn.interrupt").collect();
        assert_eq!(stops.len(), 1);
        assert_eq!(stops[0].1, json!({"thread":"rca-chat","turn":"rca-turn"}));
    }

    #[test]
    fn given_a_running_chat_when_sending_the_same_steer_twice_then_each_rpc_is_answered_and_rca_receives_one_follow_up() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        create(&mut mapper);
        assert!(matches!(mapper.handle(turn("wait")), Ok(Mapped::Turn { .. })));
        let line = |id| json!({"jsonrpc":"2.0","id":id,"method":"steer","params":{
            "type":"query","id":"chat","agentType":"codex","prompt":"Go left","message":"Go left",
            "options":{"turnId":"unused-new-turn","userMessageId":"follow-up","workspaceId":"workspace"}
        }});
        for rpc_id in [29, 30] {
            let frame = json!({"type":"invoke","id":13,"cmd":"rpc_to_sidecar","args":{"line":line(rpc_id).to_string()}});
            let operation = conductor_serve::domain::operation::classify(&frame).unwrap();
            assert_eq!(mapper.handle(operation), Ok(Mapped::SidecarReply(rpc_id, json!({}))));
        }
        let steers: Vec<_> = agent.calls.iter().filter(|(method, _)| method == "turn.steer").collect();
        assert_eq!(steers.len(), 1);
        assert_eq!(steers[0].1, json!({"thread":"rca-chat","turn":"rca-turn","prompt":"Go left","client_message_id":"follow-up"}));
    }

    #[test]
    fn given_a_gateway_approval_when_the_decision_is_retried_then_rca_receives_it_once() {
        use agent_api_agent::requests::Decision;
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        let reply = |id, decision| Operation::ApprovalReply { id, decision, plan: false };
        assert!(mapper.handle(reply(-2, Decision::Decline)).is_err());
        for _ in 0..2 {
            assert_eq!(mapper.handle(reply(-1, Decision::Decline)), Ok(Mapped::Reply(Value::Null)));
        }
        assert!(mapper.handle(reply(-1, Decision::Accept)).is_err());
        assert_eq!(agent.calls, [("approval.answer".to_string(),
            json!({"thread":"rca-chat","approval":"approval","decision":"decline"}))]);
    }

    #[test]
    fn given_a_two_question_form_when_submitting_then_only_a_complete_reply_routes_once() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        let reply = |mapper: &mut Mapper<'_>, answers: &[&str]| {
            let line = json!({"jsonrpc":"2.0","id":-3,"result":{"answers":answers,"cancelled":false}});
            let frame = json!({"type":"invoke","id":12,"cmd":"rpc_to_sidecar","args":{"line":line.to_string()}});
            mapper.handle(conductor_serve::domain::operation::classify(&frame).unwrap())
        };
        assert!(reply(&mut mapper, &["one"]).is_err());
        for _ in 0..2 {
            assert_eq!(reply(&mut mapper, &["one", "two"]), Ok(Mapped::Reply(Value::Null)));
        }
        assert_eq!(agent.calls, [("input.answer".to_string(),
            json!({"thread":"rca-chat","request":"question","answer":["one","two"]}))]);
    }

    #[test]
    fn inline_file_mentions_are_scoped_to_the_mapped_checkout() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        create(&mut mapper);
        let mention = "@⟦README.md⟧(%2Ffixture%2Fcheckout%2FREADME.md)  Read the file.";
        let send = |attachment: &str| {
            let mut query = turn(mention);
            let Operation::Turn { attachment_paths, .. } = &mut query else { unreachable!() };
            attachment_paths.push(attachment.into());
            query
        };

        for path in ["/fixture/another-workspace/README.md", "/fixture/checkout-prefix/README.md", "/fixture/checkout"] {
            assert!(mapper.handle(send(path)).is_err());
        }
        assert!(matches!(mapper.handle(send("/fixture/checkout/README.md")), Ok(Mapped::Turn { .. })));
        let sends: Vec<_> = agent.calls.iter().filter(|(method, _)| method == "turn.start").collect();
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].1["prompt"], mention);
        assert_eq!(sends[0].1["workspace_attachment_paths"], json!(["README.md"]));
    }

    #[test]
    fn linked_directories_follow_the_current_turn() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        create(&mut mapper);
        let send = |id: &str, paths: Value| {
            let mut query = turn(id);
            let Operation::Turn { turn, config, .. } = &mut query else { unreachable!() };
            *turn = id.into();
            *config = Some(json!({"additionalDirectories": paths}));
            query
        };

        assert!(mapper.handle(send("invalid", json!([42]))).is_err());
        assert!(matches!(mapper.handle(send("first", json!(["/fixture/a", "/fixture/b"]))), Ok(Mapped::Turn { .. })));
        assert!(matches!(mapper.handle(send("second", json!(["/fixture/b"]))), Ok(Mapped::Turn { .. })));
        assert!(matches!(mapper.handle(send("third", json!([]))), Ok(Mapped::Turn { .. })));
        let sends: Vec<_> = agent.calls.iter().filter(|(method, _)| method == "turn.start").map(|(_, params)| params).collect();
        assert_eq!(sends.len(), 3);
        assert_eq!(sends[0]["linked_directories"], json!(["/fixture/a", "/fixture/b"]));
        assert_eq!(sends[1]["linked_directories"], json!(["/fixture/b"]));
        assert!(sends[2].get("linked_directories").is_none());
        assert_eq!(sends[0]["prompt"], "first");
    }

    #[test]
    fn given_two_plan_snapshots_when_reopening_then_ordered_task_results_keep_their_own_calls() {
        use agent_api_agent::{lifecycle::LifecycleEvent, HistoryResult};

        let mut events = Vec::new();
        for (call, completed) in [("plan-first", false), ("plan-final", true)] {
            let item = json!({"type":"todo_list","id":call,"items":[
                {"text":"Read fixture","completed":true},{"text":"Verify output","completed":completed}
            ]});
            for kind in ["item.started", "item.completed"] {
                let event = LifecycleEvent::ProviderEvent {
                    provider: "codex".into(), thread_id: "provider".into(),
                    event: json!({"type":kind,"item":item}),
                };
                events.push(event.into_event("rca-chat", Some("rca-turn"), events.len() as u64 + 1));
            }
        }
        let mut agent = FakeAgent {
            history: serde_json::to_value(HistoryResult::new(&events, 4, false)).unwrap(),
            ..Default::default()
        };
        let temp = tempfile::tempdir().unwrap();
        let mut state = conductor_serve::infrastructure::state::Store::open(&temp.path().join("mapper.sqlite")).unwrap();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "fixture-repo" };
        create(&mut mapper);
        let mut started = turn("Show tasks.");
        let Operation::Turn { config, .. } = &mut started else { unreachable!() };
        *config = Some(json!({}));
        mapper.handle(started).unwrap();
        let Mapped::Reply(Value::Array(rows)) = mapper.handle(Operation::History {
            chat: "chat", limit: 10, offset: 0,
        }).unwrap() else { panic!("expected persisted transcript rows") };
        let messages: Vec<Value> = rows.iter().filter_map(|row| {
            serde_json::from_str(row["content"].as_str()?).ok()
        }).collect();
        assert_eq!(messages.len(), 4);
        for (pair, call, status) in [
            (&messages[0..2], "plan-first", "pending"),
            (&messages[2..4], "plan-final", "completed"),
        ] {
            assert_eq!(pair[0]["message"]["content"][0],
                json!({"type":"tool_use","id":call,"name":"TaskList","input":{}}));
            let result = &pair[1]["message"]["content"][0];
            assert_eq!(result["tool_use_id"], call);
            assert_eq!(serde_json::from_str::<Value>(result["content"].as_str().unwrap()).unwrap(), json!([
                {"id":"1","subject":"Read fixture","status":"completed"},
                {"id":"2","subject":"Verify output","status":status}
            ]));
        }
    }

    #[test]
    fn reopened_codex_transcript_contains_the_command_and_its_ordered_result() {
        use agent_api_agent::{
            lifecycle::LifecycleEvent, HistoryResult, OutputStream, ThreadEvent,
        };
        // Given a Codex turn with a failed command and output on both streams.
        let agent_session = LifecycleEvent::ProviderEvent {
            provider: "codex".into(),
            thread_id: "provider-session".into(),
            event: json!({"type":"thread.started"}),
        }
        .into_event("rca-chat", Some("rca-turn"), 1);
        let events = [
            agent_session,
            ThreadEvent::ToolStarted {
                call: "command-1".into(),
                tool: "command".into(),
                args: json!({"command":"printf fixture"}),
            }
            .into_event("rca-chat", Some("rca-turn"), 2),
            ThreadEvent::ToolOutput {
                call: "command-1".into(),
                stream: OutputStream::Stdout,
                data: "fixture ".into(),
            }
            .into_event("rca-chat", Some("rca-turn"), 3),
            ThreadEvent::ToolOutput {
                call: "command-1".into(),
                stream: OutputStream::Stderr,
                data: "result".into(),
            }
            .into_event("rca-chat", Some("rca-turn"), 4),
            ThreadEvent::ToolFinished {
                call: "command-1".into(),
                ok: false,
                result: json!({}),
            }
            .into_event("rca-chat", Some("rca-turn"), 5),
        ];
        let mut agent = FakeAgent {
            history: serde_json::to_value(HistoryResult::new(&events, 5, false)).unwrap(),
            ..Default::default()
        };
        let temp = tempfile::tempdir().unwrap();
        let mut state =
            conductor_serve::infrastructure::state::Store::open(&temp.path().join("mapper.sqlite"))
                .unwrap();
        let mut mapper = Mapper {
            agent: &mut agent,
            state: &mut state,
            project: "project",
            repository: "fixture-repo",
        };
        create(&mut mapper);
        let mut started = turn("Fixture prompt");
        let Operation::Turn { config, .. } = &mut started else {
            unreachable!("the turn fixture returns a Turn");
        };
        *config = Some(json!({}));
        mapper.handle(started).unwrap();

        // When the renderer asks for stored history through the mapper.
        let Mapped::Reply(Value::Array(rows)) = mapper
            .handle(Operation::History {
                chat: "chat",
                limit: 10,
                offset: 0,
            })
            .unwrap()
        else {
            panic!("expected persisted transcript rows");
        };
        // Then the command and result arrive as the same two ordered rows as native chat history.
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1]["transcript_rowid"], 2);
        assert_eq!(rows[2]["transcript_rowid"], 5);
        let decode =
            |row: &Value| serde_json::from_str::<Value>(row["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            decode(&rows[1]),
            json!({
                "type":"assistant","session_id":"provider-session","message":{"role":"assistant","content":[
                    {"type":"tool_use","id":"command-1","name":"Bash","input":{"command":"printf fixture"}}
                ]}
            })
        );
        assert_eq!(
            decode(&rows[2]),
            json!({
                "type":"user","session_id":"provider-session","message":{"role":"user","content":[
                    {"type":"tool_result","tool_use_id":"command-1","content":"fixture result","is_error":true}
                ]}
            })
        );
    }

    #[test]
    fn given_a_failed_codex_turn_when_reopening_then_history_returns_the_provider_error() {
        use agent_api_agent::{FinishReason, HistoryResult, ThreadEvent};

        let failed = ThreadEvent::TurnFinished {
            reason: FinishReason::Failed,
            cause: None,
            provider_completion: Some(json!({
                "thread_id":"provider-session","error":{"message":"Fixture failed.","codexErrorInfo":"other"}
            })),
        }.into_event("rca-chat", Some("failed"), 1);
        let mut agent = FakeAgent {
            history: serde_json::to_value(HistoryResult::new(&[failed], 1, false)).unwrap(),
            ..Default::default()
        };
        let mut state = Memory { turns: vec!["failed"], ..Default::default() };
        let mut mapper = Mapper {
            agent: &mut agent,
            state: &mut state,
            project: "project",
            repository: "fixture-repo",
        };
        create(&mut mapper);
        let Mapped::Reply(Value::Array(rows)) = mapper
            .handle(Operation::History { chat: "chat", limit: 10, offset: 0 })
            .unwrap() else { panic!("expected persisted transcript rows") };
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["turn_id"], "failed");
        assert_eq!(rows[0]["is_resumable_message"], 0);
        let content: Value = serde_json::from_str(rows[0]["content"].as_str().unwrap()).unwrap();
        assert_eq!(content, json!({
            "type":"error","content":"Fixture failed.","session_id":"provider-session",
            "willRetry":false,"errorInfo":"other"
        }));
    }

    #[test]
    fn reopened_history_omits_replies_and_tools_from_a_rolled_back_turn() {
        use agent_api_agent::{lifecycle::LifecycleEvent, Role, ThreadEvent};


        let reply = |turn, text, seq| LifecycleEvent::ProviderEvent {
            provider: "codex".into(),
            thread_id: "provider".into(),
            event: json!({"type":"item.completed","item":{"type":"agentMessage","text":text}}),
        }.into_event("rca-chat", Some(turn), seq);
        let message = |turn, text: &str, seq| ThreadEvent::MessageDelta {
            role: Role::User,
            text: text.into(),
            attachments: vec![],
        }.into_event("rca-chat", Some(turn), seq);
        let events = [
            message("kept", "Keep this prompt.", 1),
            reply("kept", "Keep this reply.", 2),
            message("dropped", "Discard this prompt.", 3),
            reply("dropped", "Discard this reply.", 4),
            ThreadEvent::ToolStarted {
                call: "call".into(),
                tool: "command".into(),
                args: json!({"command":"printf dropped"}),
            }.into_event("rca-chat", Some("dropped"), 5),
            LifecycleEvent::RolledBack {
                to_turn: "kept".into(),
                dropped: vec!["dropped".into()],
                restored_files: false,
            }.into_event("rca-chat", Some("kept"), 6),
            message("later", "Later prompt.", 7),
            reply("later", "Later reply.", 8),
        ];
        let mut state = Memory { turns: vec!["kept", "dropped", "later"], ..Default::default() };
        let mut agent = FakeAgent {
            history: serde_json::to_value(agent_api_agent::HistoryResult::new(&events, 8, false)).unwrap(),
            ..Default::default()
        };
        let mut mapper = Mapper {
            agent: &mut agent,
            state: &mut state,
            project: "project",
            repository: "fixture-repo",
        };
        create(&mut mapper);
        let Mapped::Reply(Value::Array(rows)) = mapper
            .handle(Operation::History { chat: "chat", limit: 10, offset: 0 })
            .unwrap() else { panic!("expected persisted transcript rows") };
        let returned: Vec<_> = rows.iter().map(|row| row["transcript_rowid"].as_u64().unwrap()).collect();
        assert_eq!(returned, [1, 2, 7, 8]);
    }

    #[test]
    fn codex_reset_keeps_the_selected_turn_and_replays_its_receipt() {
        use agent_api_agent::{HistoryResult, ThreadEvent};
        let events = [
            ThreadEvent::TurnStarted {}.into_event("rca-chat", Some("keep"), 1),
            ThreadEvent::TurnStarted {}.into_event("rca-chat", Some("drop"), 2),
        ];
        let mut agent = FakeAgent {
            history: serde_json::to_value(HistoryResult::new(&events, 2, false)).unwrap(),
            ..Default::default()
        };
        let mut state = Memory::default();
        let mut mapper = Mapper {
            agent: &mut agent,
            state: &mut state,
            project: "project",
            repository: "fixture-repo",
        };
        create(&mut mapper);
        let reset = || Operation::Rollback {
            chat: "chat".into(), session: "provider".into(),
            count: 1, rpc_id: 9, invoke_id: 746,
        };
        assert_eq!(mapper.handle(reset()), Ok(Mapped::SidecarReply(9, Value::Null)));
        assert_eq!(mapper.handle(reset()), Ok(Mapped::SidecarReply(9, Value::Null)));
        assert_eq!(
            agent.calls.iter().filter(|(method, _)| method == "thread.rollback").collect::<Vec<_>>(),
            [&("thread.rollback".into(), json!({
                "thread":"rca-chat","turn":"keep","restore_files":false,
                "codex":{"session":"provider","expected_tip":"drop"}
            }))]
        );
    }

    #[test]
    fn given_mapped_codex_usage_when_the_panel_opens_then_the_latest_context_and_available_quota_are_returned() {
        use agent_api_agent::lifecycle::LifecycleEvent;
        let counts = json!({"totalTokens":1290,"inputTokens":1234,"cachedInputTokens":0,"outputTokens":56,"reasoningOutputTokens":0});
        let limits = json!({"limitId":"codex","limitName":"Codex","primary":{"usedPercent":24,"windowDurationMins":300,"resetsAt":1700000000},"planType":"plus"});
        for report_limits in [false, true] {
            let update = |seq, payload| LifecycleEvent::ProviderEvent {
                provider: "codex".into(), thread_id: "provider".into(), event: payload,
            }.into_event("rca-chat", Some("rca-turn"), seq);
            let mut events = vec![update(1, json!({"type":"thread.token_usage.updated","tokenUsage":{
                "total":{"totalTokens":9000},"last":counts,"modelContextWindow":10000
            }}))];
            if report_limits {
                events.push(update(2, json!({"type":"account.rate_limits.updated","rateLimits":limits})));
            }
            let mut agent = FakeAgent {
                history: serde_json::to_value(agent_api_agent::HistoryResult::new(&events, events.len() as u64, false)).unwrap(),
                ..Default::default()
            };
            let mut state = Memory::default();
            let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
            create(&mut mapper);
            let request = json!({"jsonrpc":"2.0","id":9,"method":"contextUsage","params":{"type":"context_usage","agentType":"codex","id":"chat"}});
            let envelope = json!({"type":"invoke","id":1,"cmd":"rpc_to_sidecar","args":{"line":request.to_string()}});
            let operation = conductor_serve::domain::operation::classify(&envelope).unwrap();
            let Ok(Mapped::SidecarReply(9, reply)) = mapper.handle(operation) else {
                panic!("expected mapped usage response");
            };
            let mut expected = counts.clone();
            expected["percentUsed"] = json!(12.9);
            expected["modelContextWindow"] = json!(10000);
            if report_limits {
                let mut limits = limits.clone();
                limits.as_object_mut().unwrap().remove("limitId");
                expected["rateLimits"] = limits;
            }
            assert_eq!(reply, json!({"id":"chat","type":"context_usage","agentType":"codex","contextUsageData":expected}));
            assert_eq!(agent.calls.last().unwrap().1["thread"], "rca-chat");
        }
    }

    #[test]
    fn given_a_codex_goal_when_submitted_twice_then_rca_receives_one_turn_with_the_exact_objective() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        create(&mut mapper);
        let prompt = "/goal Verify checkout\nKeep the reports";
        let result = mapper.handle(turn(prompt)).unwrap();
        assert_eq!(mapper.handle(turn(prompt)), Ok(result));
        assert_eq!(agent.calls.iter().filter(|(method, _)| method == "turn.start").count(), 1);
        let (_, sent) = agent.calls.last().unwrap();
        assert_eq!(sent["goal_objective"], "Verify checkout\nKeep the reports");
        assert_eq!(sent["prompt"], prompt);
    }

    #[test]
    fn given_goal_resume_when_the_mapper_reconnects_then_it_starts_one_turn_without_a_new_objective() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        create(&mut mapper);
        let result = mapper.handle(turn("/goal resume")).unwrap();
        let mut reconnected = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
        assert_eq!(reconnected.handle(turn("/goal resume")), Ok(result));
        let starts: Vec<_> = agent.calls.iter().filter(|(method, _)| method == "turn.start").collect();
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].1["resume_goal"], true);
        assert!(starts[0].1.get("goal_objective").is_none());
    }

    #[test]
    fn given_a_goal_panel_command_when_replayed_then_rca_receives_one_provider_control() {
        for command in ["pause", "clear"] {
            let mut agent = FakeAgent::default();
            let mut state = Memory::default();
            let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "project", repository: "repo" };
            create(&mut mapper);
            let prompt = format!("/goal {command}");
            let result = mapper.handle(turn(&prompt)).unwrap();
            assert_eq!(mapper.handle(turn(&prompt)), Ok(result));
            let starts: Vec<_> = agent.calls.iter().filter(|(method, _)| method == "turn.start").collect();
            assert_eq!(starts.len(), 1);
            assert_eq!(starts[0].1["goal_control"], command);
            assert!(starts[0].1.get("goal_objective").is_none());
        }
    }

    #[test]
    fn repeated_turn_reuses_the_rca_ids_across_mapper_instances() {
        let mut agent = FakeAgent::default();
        let mut state = Memory::default();
        let expected = Ok(Mapped::Turn {
            thread: "rca-chat".into(),
            rca_turn: "rca-turn".into(),
        });
        {
            let mut mapper = Mapper {
                agent: &mut agent,
                state: &mut state,
                project: "project",
                repository: "fixture-repo",
            };
            create(&mut mapper);
            assert_eq!(mapper.handle(turn("Hello")), expected);
        }
        let mut reconnected = Mapper {
            agent: &mut agent,
            state: &mut state,
            project: "project",
            repository: "fixture-repo",
        };
        assert_eq!(reconnected.handle(turn("Hello")), expected);
        assert!(reconnected.handle(turn("Other prompt")).is_err());
        assert_eq!(
            agent.calls,
            [
                (
                    "worktree.create".into(),
                    json!({"workspace":"fixture-repo","worktree":"checkout","branch":"checkout/abcde","base":"fixture-target"})
                ),
                (
                    "thread.create".into(),
                    json!({"thread":"chat","workspace":"rca-workspace","driver":"codex"})
                ),
                (
                    "turn.start".into(),
                    json!({"thread":"rca-chat","workspace":"rca-workspace","driver":"codex","prompt":"Hello"})
                ),
            ]
        );
    }

    #[test]
    fn an_ambiguous_turn_reply_cannot_start_a_second_turn() {
        let mut agent = FakeAgent {
            lost_turn_reply: true,
            ..Default::default()
        };
        let mut state = Memory::default();
        let mut mapper = Mapper {
            agent: &mut agent,
            state: &mut state,
            project: "project",
            repository: "fixture-repo",
        };
        create(&mut mapper);
        assert!(mapper.handle(turn("Hello")).is_err());
        assert!(mapper.handle(turn("Hello")).is_err());
        assert_eq!(
            agent
                .calls
                .iter()
                .filter(|(method, _)| method == "turn.start")
                .count(),
            1
        );
    }
}

mod captured_requests {
    use serde_json::{json, Value};
    use conductor_serve::domain::operation::{classify, Operation};

    fn sql(cmd: &str, query: &str, values: Value) -> Value {
        json!({"type":"invoke","id":17,"cmd":cmd,"args":{"db":"sqlite:conductor.db","query":query,"values":values}})
    }

    #[test]
    fn workspace_request_keeps_the_captured_checkout_identity_and_base() {
        let request = sql("plugin:sql|execute",
            "INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path, archive_commit, sandbox_provider, creator_user_id, organization_id, permission_level, restricted, access_level, remote_file_sync_enabled, creator_client_id, workspace_template_id, is_computer_admin, last_activity_at, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, datetime('now'), datetime('now'))",
            json!(["c-workspace","c-workspace","project","sanaa",null,null,"sanaa/a1b2c","sanaa/a1b2c","initializing","inProgress","fixture-target","fixture-target",null,"/fixture/workspaces/sanaa",null,null,null,null,null,false,null,false,null,null,false,"2026-11-30T00:00:00Z"]));
        assert_eq!(
            classify(&request),
            Ok(Operation::Workspace {
                id: "c-workspace",
                project: "project",
                name: "sanaa",
                branch: "sanaa/a1b2c",
                base: Some("fixture-target"),
                path: "/fixture/workspaces/sanaa",
            })
        );
    }

    #[test]
    fn guarded_starter_chat_uses_the_captured_driver_and_model_positions() {
        let request = sql(
            "plugin:sql|execute",
            "INSERT INTO sessions (id, workspace_id, status, claude_session_id, last_user_message_at, last_message_at, agent_type, model, acp_config, permission_mode, codex_thinking_level, agent_personality, fast_mode, claude_effort_level, feed_offset, created_at, updated_at)
             SELECT ?, ?, 'idle', NULL, NULL, NULL, ?, ?, ?, ?, ?, ?, ?, ?, -1, ?, ?
             WHERE ? OR EXISTS (SELECT 1 FROM workspaces WHERE local_id = ?)",
            json!(["starter","workspace","codex","fixture-model",null,"default","medium","default",0,"default","fixture-time","fixture-time",0,"workspace"]),
        );
        assert_eq!(
            classify(&request),
            Ok(Operation::Chat {
                id: "starter",
                workspace: "workspace",
                driver: "codex",
                model: Some("fixture-model"),
            })
        );
    }

    #[test]
    fn chat_and_transcript_page_preserve_the_renderer_ids_and_pagination() {
        let chat = sql("plugin:sql|execute",
            "INSERT INTO sessions (id, workspace_id, status, claude_session_id, last_user_message_at, last_message_at, agent_type, model, acp_config, permission_mode, codex_thinking_level, agent_personality, fast_mode, claude_effort_level, feed_offset, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULLIF(?,0), ?, ?, ?, ?, ?, NULL, datetime('now'), datetime('now'))",
            json!(["c-chat","c-workspace","idle","runtime",null,"2026-11-30T00:00:00Z","codex","gpt-5.6-sol",0,"default",null,null,0,null]));
        let history = sql("plugin:sql|select",
            "SELECT id, sdk_message_id, last_assistant_message_id, session_id, role, content, created_at, turn_id, sent_at, full_message, cancelled_at, model, is_resumable_message, queue_order, sender_id, sender_session_id, sender_api_key_name, sender_source, rowid AS transcript_rowid FROM session_messages WHERE session_id = ? AND sent_at IS NOT NULL ORDER BY sent_at, rowid LIMIT ? OFFSET ?",
            json!(["c-chat",25,50]));
        assert_eq!(
            classify(&chat),
            Ok(Operation::Chat {
                id: "c-chat",
                workspace: "c-workspace",
                driver: "codex",
                model: Some("gpt-5.6-sol")
            })
        );
        assert_eq!(
            classify(&history),
            Ok(Operation::History {
                chat: "c-chat",
                limit: 25,
                offset: 50
            })
        );
        let queued = sql("plugin:sql|select", "SELECT * FROM session_messages WHERE session_id = ? AND sent_at IS NULL AND cancelled_at IS NULL ORDER BY COALESCE(queue_order, 0), created_at, id", json!(["c-chat"]));
        assert_eq!(classify(&queued), Ok(Operation::Native));
    }

    #[test]
    fn unsupported_lifecycle_writes_are_refused_before_native_forwarding() {
        for query in [
            "DELETE FROM sessions WHERE id = ?",
            "delete from workspaces WHERE id = ?",
            "UPDATE workspaces SET archived_at = ? WHERE id = ?",
        ] {
            let request = sql("plugin:sql|execute", query, json!(["id"]));
            assert_eq!(
                classify(&request),
                Err("Unsupported Conductor workspace or chat lifecycle operation")
            );
        }
    }

    #[test]
    fn pinned_codex_reset_is_classified_as_a_mapped_operation() {
        let request = |num_turns| json!({"type":"invoke","id":746,"cmd":"rpc_to_sidecar","args":{"line":
            json!({"jsonrpc":"2.0","id":9,"method":"codexRollback","params":{
                "type":"codex_rollback","id":"chat","agentType":"codex","numTurns":num_turns,"threadId":"provider-session"
            }}).to_string()
        }});
        assert!(!matches!(classify(&request(1)).unwrap(), Operation::Native));
        assert!(classify(&request(0)).is_err());
    }

    #[test]
    fn only_a_complete_query_can_start_an_rca_turn() {
        let request = |message: Value| json!({"type":"invoke","id":21,"cmd":"rpc_to_sidecar","args":{"agent":null,"line":message.to_string()}});
        let query = json!({"jsonrpc":"2.0","method":"query","params":{"type":"query","id":"c-chat","agentType":"codex","message":"Hello","prompt":"Hello","options":{"workspaceId":"c-workspace","turnId":"c-turn","userMessageId":"c-prompt","model":"gpt-5.6-sol"}}});
        assert_eq!(
            classify(&request(query.clone())),
            Ok(Operation::Turn {
                chat: "c-chat".into(),
                workspace: "c-workspace".into(),
                turn: "c-turn".into(),
                user_message: "c-prompt".into(),
                driver: "codex".into(),
                prompt: "Hello".into(),
                attachment_paths: Vec::new(),
                model: Some("gpt-5.6-sol".into()),
                config: Some(json!({
                    "collaborationMode":"default","model":"gpt-5.6-sol","thinkingLevel":null,
                    "personality":null,"fastMode":false,"ultrafast":false,"requiresToolApprovals":false,
                    "autoPermissionModeEnabled":false,"additionalDirectories":[],"chromeEnabled":false,
                    "localExecutionMcpEnabled":false,"getDiffCommentsEnabled":true,
                    "localControlToolsEnabled":true,"localArtifactsEnabled":true,"previewSurfaceToolsEnabled":false
                })),
            })
        );
        // A dropped file stays relative to the workspace and cannot name a different directory.
        let mut dropped = query.clone();
        let pointer = "/params/options/localMessageEnrichment";
        dropped["params"]["options"]["localMessageEnrichment"] = json!({
            "attachmentPaths": [".context/attachments/fixture/test note.txt"]
        });
        assert!(matches!(classify(&request(dropped.clone())), Ok(Operation::Turn {
            attachment_paths, ..
        }) if attachment_paths == [".context/attachments/fixture/test note.txt"]));
        dropped.pointer_mut(pointer).unwrap()["attachmentPaths"] =
            json!(["/fixture/checkout/README.md"]);
        assert!(matches!(classify(&request(dropped.clone())), Ok(Operation::Turn {
            attachment_paths, ..
        }) if attachment_paths == ["/fixture/checkout/README.md"]));
        dropped.pointer_mut(pointer).unwrap()["attachmentPaths"] = json!(["README.md"]);
        assert!(matches!(classify(&request(dropped.clone())), Ok(Operation::Turn {
            attachment_paths, ..
        }) if attachment_paths == ["README.md"]));
        for path in [".context/attachments/../outside.txt", "/fixture/checkout/../outside.txt"] {
            dropped.pointer_mut(pointer).unwrap()["attachmentPaths"] = json!([path]);
            assert!(classify(&request(dropped.clone())).is_err());
        }
        // Given a pinned Claude query, the selected model goes to RCA's Claude driver.
        let mut claude = query.clone();
        claude["params"]["agentType"] = json!("claude");
        claude["params"]["options"]["model"] = json!("sonnet-4-6");
        claude["params"]["options"]["permissionMode"] = json!("plan");
        assert!(matches!(classify(&request(claude)), Ok(Operation::Turn {
            driver, model, config: Some(config), ..
        }) if driver == "claudeAgent"
            && model.as_deref() == Some("sonnet-4-6")
            && config["provider"] == "claude"
            && config["collaborationMode"] == "plan"));

        let mut malformed = query;
        malformed["params"]["options"]["userMessageId"] = Value::Null;
        assert!(classify(&request(malformed)).is_err());
    }
}

#[test]
fn loopback_gateway_forwards_native_websocket_and_shutdown() {
    use serde_json::Value;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::process::{Command, Stdio};
    use std::time::Duration;
    use tungstenite::{accept, connect, Message};

    let native = TcpListener::bind("127.0.0.1:0").unwrap();
    let native_addr = native.local_addr().unwrap();
    let native_rename = serde_json::json!({"type":"invoke","id":2,"cmd":"plugin:sql|execute","args":{
        "db":"sqlite:conductor.db","query":"UPDATE sessions SET title = ? WHERE id = ?",
        "values":["Renamed locally","native-only-chat"]
    }});
    let upstream_rename = native_rename.clone();
    let upstream = std::thread::spawn(move || {
        let mut socket = accept(native.accept().unwrap().0).unwrap();
        let received = socket.read().unwrap();
        assert_eq!(
            received.into_text().unwrap(),
            r#"{"type":"invoke","id":1,"cmd":"get_db_uri","args":{}}"#
        );
        socket
            .send(Message::Text(
                r#"{"type":"response","id":1,"ok":true,"result":"sqlite:conductor.db"}"#.into(),
            ))
            .unwrap();
        let received: Value = serde_json::from_str(&socket.read().unwrap().into_text().unwrap()).unwrap();
        assert_eq!(received, upstream_rename);
        socket.send(Message::Text(
            r#"{"type":"response","id":2,"ok":true,"result":[1,1]}"#.into(),
        )).unwrap();
        let (mut stream, _) = native.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut request = [0; 2048];
        let read = stream.read(&mut request).unwrap();
        assert!(request[..read].starts_with(b"POST /v1/shutdown HTTP/1.1\r\n"));
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"closed\":true}").unwrap();
    });
    let dirs = tempfile::tempdir().unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_conductor-serve"))
        .args([
            "serve",
            "--native",
            &native_addr.to_string(),
            "--rca",
            "127.0.0.1:1",
            "--project",
            "fixture-project",
            "--repository",
            "fixture-repo",
            "--state",
        ])
        .arg(dirs.path().join("state.sqlite"))
        .env("CONDUCTOR_RCA_BEARER", "fixture-only")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    struct Stop(std::process::Child);
    impl Drop for Stop {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut ready = String::new();
    let mut child = Stop(child);
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    let status: Value = serde_json::from_str(&ready).unwrap();
    let addr = status["listen"].as_str().unwrap();
    let (mut client, _) = connect(format!("ws://{addr}/v1/events")).unwrap();
    client
        .send(Message::Text(
            r#"{"type":"invoke","id":1,"cmd":"get_db_uri","args":{}}"#.into(),
        ))
        .unwrap();
    let reply: Value = serde_json::from_str(&client.read().unwrap().into_text().unwrap()).unwrap();
    assert_eq!(reply["result"], "sqlite:conductor.db");
    // When a native-only chat is renamed, the gateway forwards it even with no RCA server.
    client.send(Message::Text(native_rename.to_string().into())).unwrap();
    let reply: Value = serde_json::from_str(&client.read().unwrap().into_text().unwrap()).unwrap();
    assert_eq!(reply["result"], serde_json::json!([1, 1]));
    let reply = cli_http::Request::post(&format!("http://{addr}/v1/shutdown"))
        .send()
        .unwrap();
    assert_eq!(reply.status, 200);
    assert_eq!(reply.text(), r#"{"closed":true}"#);
    upstream.join().unwrap();
}

#[test]
fn reconnect_between_opening_notifications_replays_only_the_undelivered_start() {
    use agent_api_agent::{Role, ThreadEvent};
    use conductor_serve::domain::wire::NotificationOrder;

    let started = ThreadEvent::TurnStarted {}.into_event("thread", Some("turn"), 3);
    let message = ThreadEvent::message_delta(Role::User, "Fixture prompt".into()).into_event(
        "thread",
        Some("turn"),
        4,
    );
    let mut opening = NotificationOrder::default();
    assert!(opening
        .order(started.clone())
        .into_iter()
        .all(|event| event.is_none()));
    let [Some(user), Some(turn)] = opening.order(message.clone()) else {
        panic!("expected the user message and the turn start");
    };
    assert_eq!((user.seq, user.kind.as_str()), (3, "message.delta"));
    assert_eq!((turn.seq, turn.kind.as_str()), (4, "turn.started"));

    let mut reconnect = NotificationOrder::default();
    let remaining: Vec<_> = [started, message]
        .into_iter()
        .flat_map(|event| reconnect.order(event).into_iter().flatten())
        .filter(|event| event.seq > user.seq)
        .collect();
    assert_eq!(remaining, [turn]);
}

#[test]
fn reconnect_after_turn_completion_replays_the_end_checkpoint() {
    use agent_api_agent::{
        lifecycle::{events::CheckpointPhase, LifecycleEvent},
        FinishReason, ThreadEvent,
    };
    use conductor_serve::domain::wire::NotificationOrder;

    let checkpoint = LifecycleEvent::CheckpointCreated {
        phase: CheckpointPhase::End,
        reference: "refs/rca/checkpoints/thread/turn-end".into(),
        commit: "checkpoint-commit".into(),
        changes: Some(Vec::new()),
    }
    .into_event("thread", Some("turn"), 19);
    let finished = ThreadEvent::TurnFinished {
        reason: FinishReason::Completed,
        cause: None,
        provider_completion: None,
    }
    .into_event("thread", Some("turn"), 20);
    let mut order = NotificationOrder::default();
    assert!(order
        .order(checkpoint.clone())
        .into_iter()
        .all(|event| event.is_none()));
    let [Some(turn), Some(checkpoint_notice)] = order.order(finished.clone()) else {
        panic!("expected the turn completion and end checkpoint");
    };
    assert_eq!((turn.seq, turn.kind.as_str()), (19, "turn.finished"));
    assert_eq!(
        (checkpoint_notice.seq, checkpoint_notice.kind.as_str()),
        (20, "turn.checkpoint_created")
    );

    let mut reconnect = NotificationOrder::default();
    let remaining: Vec<_> = [checkpoint, finished]
        .into_iter()
        .flat_map(|event| reconnect.order(event).into_iter().flatten())
        .filter(|event| event.seq > turn.seq)
        .collect();
    assert_eq!(remaining, [checkpoint_notice]);
}

#[test]
fn given_a_pending_tool_approval_when_reopening_the_gateway_then_the_request_keeps_its_route() {
    use conductor_serve::infrastructure::state::{Store, Track};
    use conductor_serve::application::ports::State;
    use conductor_serve::domain::{operation::{classify, Operation}, wire::command_approval};
    use serde_json::{json, Value};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mapper.sqlite");
    let track = Track { chat: "chat".into(), turn: "ui-turn".into(), user_message: "user".into(),
        thread: "rca-chat".into(), rca_turn: "rca-turn".into() };
    let args = json!({"command":"printf fixture","cwd":"/fixture","reason":"Fixture request"});
    let request = command_approval(&track.chat, "approval", &args).unwrap();
    let mut store = Store::open(&path).unwrap();
    store.track(&track).unwrap();
    let frame = store.open_request(&track, 3, "approval", "toolApproval", &request).unwrap().unwrap();
    drop(store);
    {
        use sqlx::{ConnectOptions, Executor};
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let mut db = sqlx::sqlite::SqliteConnectOptions::new().filename(&path).connect().await.unwrap();
            db.execute("ALTER TABLE approvals DROP COLUMN method").await.unwrap();
        });
    }

    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.cursor("chat").unwrap(), 3);
    assert_eq!(store.pending_requests().unwrap(), std::slice::from_ref(&frame));
    let rpc: Value = serde_json::from_str(frame["payload"]["line"].as_str().unwrap()).unwrap();
    let id = rpc["id"].as_i64().unwrap();
    assert!(id < 0);
    assert_eq!(rpc["method"], "toolApproval");
    assert_eq!(rpc["params"], request);
    let response = |id| {
        let line = json!({"jsonrpc":"2.0","id":id,"result":{"decision":"deny"}});
        json!({"type":"invoke","id":44,"cmd":"rpc_to_sidecar","args":{"line":line.to_string()}})
    };
    assert!(matches!(classify(&response(-id)), Ok(Operation::Native)));
    assert!(matches!(classify(&response(id)), Ok(Operation::ApprovalReply { .. })));
    let target = store.request_target(id).unwrap().unwrap();
    assert_eq!((target.thread.as_str(), target.request.as_str(), target.pending), ("rca-chat", "approval", true));

    store.delivered(&track, 4, true).unwrap();
    assert!(store.pending_requests().unwrap().is_empty());
    assert!(!store.request_target(id).unwrap().unwrap().pending);
}

#[test]
fn given_plan_feedback_when_the_previous_decision_is_saved_then_only_a_decline_can_defer_it() {
    use agent_api_agent::requests::{ApprovalAnswerParams, Decision};
    use conductor_serve::application::ports::{State, Write};
    use conductor_serve::infrastructure::state::{Store, Track};
    use serde_json::{json, Value};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mapper.sqlite");
    let mut store = Store::open(&path).unwrap();
    for (chat, method, decision, expected) in [
        ("declined", "exitPlanMode", Decision::Decline, true),
        ("accepted", "exitPlanMode", Decision::Accept, false),
        ("tool", "toolApproval", Decision::Decline, false),
    ] {
        let track = Track { chat: chat.into(), turn: format!("{chat}-turn"), user_message: "user".into(),
            thread: format!("{chat}-thread"), rca_turn: format!("{chat}-rca-turn") };
        store.track(&track).unwrap();
        let request = json!({"sessionId":chat,"toolInput":{"plan":"Check fixture"}});
        let frame = store.open_request(&track, 3, "proposal", method, &request).unwrap().unwrap();
        let rpc: Value = serde_json::from_str(frame["payload"]["line"].as_str().unwrap()).unwrap();
        let id = rpc["id"].as_i64().unwrap().to_string();
        let args = ApprovalAnswerParams { thread: track.thread.clone(), approval: "proposal".into(), decision };
        store.claim(Write::ApprovalReply, &id, &json!({"params":args.to_value(),"context":null})).unwrap();
        assert!(!store.plan_declined(&track).unwrap());
        store.complete(Write::ApprovalReply, &id, &Value::Null, &Value::Null).unwrap();
        assert_eq!(Store::open(&path).unwrap().plan_declined(&track).unwrap(), expected);
    }
}

#[test]
fn given_a_codex_proposal_when_reconnecting_then_the_plan_and_original_approval_are_replayed() {
    use conductor_serve::infrastructure::state::{Store, Track};
    use conductor_serve::application::ports::State;
    use conductor_serve::domain::{operation::{classify, Operation}, wire::plan_state};
    use serde_json::{json, Value};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mapper.sqlite");
    let track = Track { chat: "chat".into(), turn: "ui-turn".into(), user_message: "user".into(),
        thread: "rca-chat".into(), rca_turn: "rca-turn".into() };
    let proposal = "# Fixture plan\n\nCheck the output.";
    let request = json!({"sessionId":"chat","toolInput":{"plan":proposal}});
    let key = "codex-plan:provider-turn:plan-item";
    let frame = {
        let mut store = Store::open(&path).unwrap();
        store.track(&track).unwrap();
        store.open_request(&track, 3, key, "exitPlanMode", &request).unwrap().unwrap()
    };
    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.pending_requests().unwrap(), [plan_state("chat", Some(proposal)), frame.clone()]);
    let rpc: Value = serde_json::from_str(frame["payload"]["line"].as_str().unwrap()).unwrap();
    let id = rpc["id"].as_i64().unwrap();
    let line = json!({"jsonrpc":"2.0","id":id,"result":{"approved":true,"planFilePath":"/fixture/.context/plans/fixture.md"}});
    let reply = json!({"type":"invoke","id":44,"cmd":"rpc_to_sidecar","args":{"line":line.to_string()}});
    assert!(matches!(classify(&reply), Ok(Operation::ApprovalReply { plan: true, .. })));
    let target = store.request_target(id).unwrap().unwrap();
    assert_eq!((target.request.as_str(), target.thread.as_str(), target.plan, target.pending), (key, "rca-chat", true, true));
    store.delivered(&track, 4, true).unwrap();
    assert!(store.pending_requests().unwrap().is_empty());
}

#[test]
fn given_a_codex_failure_when_projecting_the_terminal_event_then_the_provider_error_is_visible() {
    use agent_api_agent::{FinishReason, ThreadEvent};
    use conductor_serve::domain::wire::TurnIdentity;
    use serde_json::{json, Value};

    let identity = TurnIdentity {
        chat: "chat", turn: "ui-turn", user_message: "ui-message", config: None, provider_events: true,
    };
    let error = json!({"message":"Synthetic fixture failed.","codexErrorInfo":"other"});
    let finished = ThreadEvent::TurnFinished {
        reason: FinishReason::Failed,
        cause: None,
        provider_completion: Some(json!({"thread_id":"codex-thread","error":error})),
    }.into_event("rca-chat", Some("rca-turn"), 3);
    let frame = identity.project(&finished).unwrap().unwrap();
    let line: Value = serde_json::from_str(frame["payload"]["line"].as_str().unwrap()).unwrap();
    let raw = &line["params"]["event"]["rawPayload"];
    assert_eq!(raw, &json!({"event":{"type":"turn.failed","error":error},"thread_id":"codex-thread"}));
}

#[test]
fn given_a_claude_failure_when_streaming_the_turn_then_native_status_brackets_the_provider_events() {
    use agent_api_agent::{FinishReason, Role, ThreadEvent};
    use conductor_serve::domain::wire::TurnIdentity;
    use serde_json::{json, Value};

    let config = json!({"provider":"claude"});
    let identity = TurnIdentity {
        chat: "chat", turn: "ui-turn", user_message: "ui-message", config: Some(&config), provider_events: true,
    };
    let user = ThreadEvent::message_delta(Role::User, "Retry me".into())
        .into_event("rca-chat", Some("rca-turn"), 1);
    let frames = identity.working_status(&user).unwrap().expect("Claude working status");
    let status: Value = serde_json::from_str(frames[1]["payload"]["line"].as_str().unwrap()).unwrap();
    assert_eq!(status["params"], json!({
        "type":"session_status_notification","id":"chat","agentType":"claude",
        "status":"working","pendingSteerMessageIds":[]
    }));
    let finished = ThreadEvent::TurnFinished {
        reason: FinishReason::Failed, cause: None, provider_completion: None,
    }.into_event("rca-chat", Some("rca-turn"), 3);
    assert_eq!(identity.project(&finished).unwrap(), None);
    let frames = identity.terminal_status(&finished).unwrap().expect("Claude terminal status");
    let [state, status] = frames.map(|frame| {
        serde_json::from_str::<Value>(frame["payload"]["line"].as_str().unwrap()).unwrap()
    });
    assert_eq!(state["method"], "sessionStateNotification");
    assert_eq!(state["params"]["updatedLiveState"], json!({"status":"idle"}));
    assert_eq!(status["method"], "sessionStatusNotification");
    assert_eq!(status["params"], json!({"type":"session_status_notification","id":"chat","agentType":"claude","status":"idle"}));
}

#[test]
fn claude_reply_keeps_its_native_payload_and_usage() {
    use agent_api_agent::lifecycle::LifecycleEvent;
    use conductor_serve::domain::wire::TurnIdentity;
    use serde_json::{json, Value};

    let config = json!({"provider":"claude","model":"sonnet-4-6","thinkingLevel":"medium"});
    let identity = TurnIdentity {
        chat: "claude-chat",
        turn: "ui-turn",
        user_message: "ui-prompt",
        config: Some(&config),
        provider_events: true,
    };
    let raw = json!({
        "type":"result","subtype":"success","session_id":"fixture-session","is_error":false,
        "usage":{"input_tokens":30000,"cache_read_input_tokens":5500,"output_tokens":500},
        "modelUsage":{"claude-sonnet-4-6":{"contextWindow":200000}},
        "total_cost_usd":0.0001
    });
    let event = LifecycleEvent::ProviderEvent {
        provider: "claudeAgent".into(),
        thread_id: "fixture-session".into(),
        event: raw.clone(),
    }.into_event("rca-chat", Some("rca-turn"), 9);
    let frame = identity.project(&event).unwrap().expect("Claude result event");
    let line: Value = serde_json::from_str(frame["payload"]["line"].as_str().unwrap()).unwrap();
    let payload = &line["params"]["event"]["rawPayload"];
    assert_eq!(line["params"]["id"], "claude-chat");
    assert_eq!(payload["type"], "result");
    assert_eq!(payload["session_id"], raw["session_id"]);
    assert_eq!(payload["usage"], raw["usage"]);
    assert_eq!(payload["conductor_sdk_metadata"]["requestedReasoningEffort"], "medium");
    assert_eq!(payload["conductor_sdk_metadata"]["usage"]["context"]["usedTokens"], 36000);
    assert_eq!(payload["conductor_sdk_metadata"]["usage"]["context"]["windowTokens"], 200000);

    let failed = LifecycleEvent::ProviderEvent {
        provider: "claudeAgent".into(),
        thread_id: "fixture-session".into(),
        event: json!({
            "type":"result","subtype":"error_during_execution","session_id":"fixture-session",
            "is_error":true,"result":"Fixture failed.","usage":{"input_tokens":25,"output_tokens":6},
            "modelUsage":{}
        }),
    }.into_event("rca-chat", Some("rca-turn"), 10);
    let frame = identity.project(&failed).unwrap().expect("Claude error result");
    let line: Value = serde_json::from_str(frame["payload"]["line"].as_str().unwrap()).unwrap();
    let result = &line["params"]["event"]["rawPayload"];
    assert_eq!(result["result"], "Fixture failed.");
    let metadata = &result["conductor_sdk_metadata"];
    assert!(metadata.get("model").is_none());
    assert!(metadata["usage"].get("costUsd").is_none());
    assert_eq!(metadata["usage"]["context"], json!({"usedTokens":31}));
}

#[test]
fn given_two_recorded_sockets_when_inspected_then_replies_count_only_for_their_own_command() {
    use serde_json::{json, Value};
    use std::{io::Write, process::Command};

    // Given one successful command, an unanswered request and a rejected request reusing its ID on another socket.
    let send = |id, cmd| json!({"dir":"c2s","payload":{"type":"invoke","id":id,"cmd":cmd,"args":{"marker":"private-fixture-value"}}});
    let reply = |id, ok| json!({"dir":"s2c","payload":{"type":"response","id":id,"ok":ok}});
    let mut file = tempfile::NamedTempFile::new().unwrap();
    for steps in [vec![send(1,"first"), send(2,"pending"), reply(1,true)], vec![send(2,"other"),reply(2,false)]] {
        writeln!(file, "{}", json!({"op":"ws","steps":steps})).unwrap();
    }

    // When the public CLI inventories the capture.
    let output = Command::new(env!("CARGO_BIN_EXE_conductor-serve"))
        .args(["inspect-cassette","--interactions"]).arg(file.path()).output().unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();

    // Then only command names, outcomes and classifier counts are exposed.
    let commands = report["commands"].as_array().unwrap();
    assert_eq!(commands.len(), 3);
    assert_eq!((&commands[0]["command"], &commands[0]["successfulReplies"]), (&json!("first"), &json!(1)));
    assert_eq!((&commands[1]["command"], &commands[1]["errorReplies"]), (&json!("other"), &json!(1)));
    assert_eq!((&commands[2]["command"], &commands[2]["unanswered"]), (&json!("pending"), &json!(1)));
    assert_eq!(commands[2]["mapperShapes"]["delegated"], 1);
    assert!(!report.to_string().contains("private-fixture-value"));
}

#[test]
fn given_a_previous_inventory_when_comparing_captures_then_new_commands_and_new_mapper_shapes_are_distinct() {
    use serde_json::{json, Value};
    use std::{fs, process::Command};

    // Given a prior capture that delegated SQL and a new capture with an unsupported lifecycle write.
    let directory = tempfile::tempdir().unwrap();
    let baseline = directory.path().join("baseline.json");
    fs::write(&baseline, json!({"ok":true,"schema":"conductor-cassette-inventory/1","commands":[
        {"command":"plugin:sql|execute","mapperShapes":{"delegated":3}},
        {"command":"earlier","mapperShapes":{"delegated":1}}
    ]}).to_string()).unwrap();
    let interactions = directory.path().join("interactions.jsonl");
    let invoke = |id, cmd, args| json!({"dir":"c2s","payload":{"type":"invoke","id":id,"cmd":cmd,"args":args}});
    let steps = [invoke(1, "plugin:sql|execute", json!({"db":"sqlite:conductor.db", "query":"DELETE FROM sessions WHERE id = ?", "values":["private-fixture-value"]})),
                 invoke(2, "later", json!({}))];
    fs::write(&interactions, json!({"op":"ws","steps":steps}).to_string()).unwrap();

    // When the public entry point compares the capture with the saved inventory.
    let inspect = || Command::new(env!("CARGO_BIN_EXE_conductor-serve"))
        .arg("inspect-cassette").arg("--interactions").arg(&interactions).arg("--baseline").arg(&baseline).output().unwrap();
    let output = inspect();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();

    // Then the comparison identifies a new command and a newly unsupported shape of a previously seen command.
    assert_eq!(report["comparison"], json!({
        "newCommands":["later"],"onlyInBaseline":["earlier"],
        "newMapperShapes":[{"command":"later","shape":"delegated","invokes":1},{"command":"plugin:sql|execute","shape":"unsupported","invokes":1}],
        "unsupportedCommands":[{"command":"plugin:sql|execute","invokes":1}]
    }));
    assert!(!report.to_string().contains("private-fixture-value"));
    fs::write(&baseline, report.to_string()).unwrap();
    let repeated: Value = serde_json::from_slice(&inspect().stdout).unwrap();
    assert_eq!(repeated["comparison"]["newMapperShapes"], json!([]));
    assert_eq!(repeated["comparison"]["unsupportedCommands"], report["comparison"]["unsupportedCommands"]);
    fs::write(&baseline, "{}").unwrap();
    assert!(!inspect().status.success());
}

#[test]
fn given_stock_symbols_when_inspecting_a_cassette_then_only_observed_shapes_receive_mapper_counts() {
    use serde_json::{json, Value};
    use std::{fs, process::Command};

    let directory = tempfile::tempdir().unwrap();
    let symbols = directory.path().join("symbols.txt");
    fs::write(&symbols, concat!(
        "conductor_native_server::sql::__native_cmd_select\n",
        "conductor_native_server::sql::__native_cmd_close\n",
    )).unwrap();
    let interactions = directory.path().join("interactions.jsonl");
    let invoke = |id, cmd| json!({"dir":"c2s","payload":{"type":"invoke","id":id,"cmd":cmd,"args":{"marker":"private-fixture-value"}}});
    let steps = [invoke(1, "plugin:sql|select"), invoke(2, "extra")];
    fs::write(&interactions, json!({"op":"ws","steps":steps}).to_string()).unwrap();

    let inspect = || Command::new(env!("CARGO_BIN_EXE_conductor-serve"))
        .args(["inspect-cassette", "--interactions"]).arg(&interactions)
        .arg("--find-cmds").arg(&symbols).output().unwrap();
    let output = inspect();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["stockSymbols"], json!({
        "handlerCount":2,
        "observedHandlers":[{"command":"plugin:sql|select","symbol":"conductor_native_server::sql::__native_cmd_select"}],
        "unobservedHandlers":[{"command":"plugin:sql|close","symbol":"conductor_native_server::sql::__native_cmd_close"}],
        "observedWithoutHandler":["extra"]
    }));
    assert!(!report.to_string().contains("private-fixture-value"));

    fs::write(&symbols, "conductor_native_server::sql::__native_cmd_select\nconductor_native_server::sql::__native_cmd_select\n").unwrap();
    assert!(!inspect().status.success());
}

#[test]
fn discovery_checkpoint_restores_across_the_release_announcement() {
    // Given a route saved before the release announcement appeared.
    let script = r#"
from discovery_checkpoints import checkpoint_screen, checkpoints

home = '- button "Settings" [ref=e1]'
settings = '- button "Back" [ref=e6]'
start = checkpoint_screen(home)[0]
end = checkpoint_screen(settings)[0]
route = [{"screen": start, "target": "button Settings", "nextScreen": end}]
announcement = '''
    - heading "Conductor is back" [level=3] [ref=e3]
    - button "More details →" [ref=e4]
'''
screens = iter([checkpoint_screen(announcement + home), checkpoint_screen(settings)])
clicked = []
# When the route restores, then the live control is reached and its destination still matches.
assert checkpoints.restore_route(route, lambda: next(screens), clicked.append, lambda: None, wait_seconds=0) == end
assert clicked == ["e1"], clicked
assert checkpoint_screen(home + '\n- heading "History" [ref=e8]')[0] != start
"#;
    let result = std::process::Command::new("python3")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/conductor"))
        .args(["-B", "-c", script])
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn discovery_continues_after_a_rejected_input_on_a_restored_screen() {
    // Given a restored checkpoint, when a tap is rejected, then a different branch is recorded.
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/conductor/discovery_recovery_test.py"
    );
    let result = std::process::Command::new("python3")
        .args(["-B", script])
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[path = "flow/process_lifecycle.rs"]
mod process_lifecycle;
