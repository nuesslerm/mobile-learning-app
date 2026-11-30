mod mapping {
    use agent_api_proto::Method;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use t3_serve::conductor::application::{
        mapper::{Mapped, Mapper},
        ports::{Agent, Claim, State, Write},
    };
    use t3_serve::conductor::domain::operation::Operation;

    #[derive(Default)]
    struct FakeAgent {
        calls: Vec<(String, Value)>,
        lost_turn_reply: bool,
    }

    impl Agent for FakeAgent {
        fn call(&mut self, method: Method, params: Value) -> Result<Value, String> {
            self.calls.push((method.name().into(), params));
            match method.name() {
                "worktree.create" => Ok(json!({"workspace":"rca-workspace"})),
                "thread.create" => Ok(json!({"thread":{"id":"rca-chat"}})),
                "turn.start" if self.lost_turn_reply => Err("socket dropped after write".into()),
                "turn.start" => Ok(json!({"thread":"rca-chat","turn":"rca-turn"})),
                other => panic!("unexpected method {other}"),
            }
        }
    }

    #[derive(Default)]
    struct Memory(HashMap<(Write, String), (Value, Option<Value>)>);

    impl State for Memory {
        fn claim(&mut self, kind: Write, id: &str, request: &Value) -> Result<Claim, String> {
            use std::collections::hash_map::Entry;
            Ok(match self.0.entry((kind, id.into())) {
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

        fn complete(&mut self, kind: Write, id: &str, result: &Value) -> Result<(), String> {
            self.0.get_mut(&(kind, id.into())).expect("claimed").1 = Some(result.clone());
            Ok(())
        }

        fn result(&self, kind: Write, id: &str) -> Result<Option<Value>, String> {
            Ok(self
                .0
                .get(&(kind, id.into()))
                .and_then(|(_, result)| result.clone()))
        }
    }

    fn create(mapper: &mut Mapper<'_>) {
        assert_eq!(
            mapper.handle(Operation::Workspace {
                id: "workspace",
                project: "project",
                name: "checkout",
                branch: "checkout/abcde",
                base: "fixture-target",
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
            model: None,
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
    use t3_serve::conductor::domain::operation::{classify, Operation};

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
                base: "fixture-target",
                path: "/fixture/workspaces/sanaa",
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
                model: Some("gpt-5.6-sol".into()),
            })
        );
        let mut malformed = query;
        malformed["params"]["options"]["userMessageId"] = Value::Null;
        assert!(classify(&request(malformed)).is_err());
    }
}
