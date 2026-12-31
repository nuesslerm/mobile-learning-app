use super::history::{event_rows, transcript_rows};
use super::ports::{Agent, Claim, State, Write};
use crate::domain::operation::Operation;
use agent_api_agent::{
    CreateParams, GoalControl, HistoryParams, HistoryResult, InterruptParams, RenameParams, StartParams,
    TranscriptParams, TranscriptResult,
    THREAD_CREATE, THREAD_HISTORY, THREAD_RENAME, THREAD_TRANSCRIPT, TURN_INTERRUPT, TURN_START,
};
use agent_api_agent::lifecycle::{live_events, THREAD_ROLLBACK};
use agent_api_agent::queue::{SteerParams, TURN_STEER};
use agent_api_agent::requests::{ApprovalAnswerParams, InputAnswer, InputAnswerParams, InputDismissParams, APPROVAL_ANSWER, INPUT_ANSWER, INPUT_DISMISS};
use agent_api_proto::{Event, Method};
use agent_api_workspace::worktrees::WORKTREE_CREATE;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, PartialEq)]
pub enum Mapped {
    Forward,
    Reply(Value),
    SidecarReply(i64, Value),
    Turn { thread: String, rca_turn: String },
}

pub struct Mapper<'a> {
    pub agent: &'a mut dyn Agent,
    pub state: &'a mut dyn State,
    pub project: &'a str,
    pub repository: &'a str,
}

impl Mapper<'_> {
    pub fn handle(&mut self, operation: Operation<'_>) -> Result<Mapped, String> {
        match operation {
            Operation::Workspace {
                id,
                project,
                name,
                branch,
                base,
                path,
            } => {
                if self.project != project {
                    return Err("Conductor project has no configured RCA repository".into());
                }
                let params = json!({"workspace":self.repository,"worktree":name,"branch":branch,"base":base});
                self.write(
                    Write::Workspace,
                    id,
                    WORKTREE_CREATE,
                    params,
                    json!({"path":path}),
                )?;
                Ok(Mapped::Forward)
            }
            Operation::Chat {
                id,
                workspace,
                driver,
                model,
            } => {
                let remote = self.mapped_id(Write::Workspace, workspace, "/workspace")?;
                let params = CreateParams {
                    thread: Some(id.into()),
                    workspace: Some(remote),
                    driver: Some(driver.into()),
                    model: model.map(str::to_owned),
                    title: None,
                };
                self.write(
                    Write::Chat,
                    id,
                    THREAD_CREATE,
                    params.to_value(),
                    Value::Null,
                )?;
                Ok(Mapped::Forward)
            }
            Operation::RenameChat { chat, title } => {
                if let Some(mapped) = self.state.result(Write::Chat, chat)? {
                    let params = RenameParams {
                        thread: id_at(&mapped, "/thread/id")?,
                        title: title.into(),
                    };
                    self.agent.call(THREAD_RENAME, params.to_value())?;
                }
                Ok(Mapped::Forward)
            }
            Operation::Turn {
                chat,
                workspace,
                turn,
                user_message,
                driver,
                prompt,
                mut attachment_paths,
                model,
                config,
            } => {
                let thread = self.mapped_id(Write::Chat, &chat, "/thread/id")?;
                let mapped = self.mapping(Write::Workspace, &workspace)?;
                let workspace = id_at(&mapped, "/workspace")?;
                for path in attachment_paths.iter_mut().filter(|path| path.starts_with('/')) {
                    let checkout = mapped["path"]
                        .as_str()
                        .filter(|root| root.starts_with('/') && *root != "/")
                        .ok_or("Mapped RCA workspace has no checkout path")?;
                    let relative = Path::new(&*path)
                        .strip_prefix(checkout)
                        .ok()
                        .and_then(Path::to_str)
                        .filter(|path| !path.is_empty())
                        .ok_or("Conductor file reference is outside the mapped RCA checkout")?;
                    *path = relative.into();
                }
                let linked_directories = config.as_ref()
                    .and_then(|config| config.get("additionalDirectories"))
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| "Conductor linked directories must be an array of paths")?
                    .unwrap_or_default();
                let goal_objective = if driver == "codex" {
                    prompt.strip_prefix("/goal").filter(|rest| rest.starts_with(char::is_whitespace))
                        .map(str::trim).filter(|objective| !objective.is_empty()).map(str::to_owned)
                } else {
                    None
                };
                let goal_control = match goal_objective.as_deref() {
                    Some("pause") => Some(GoalControl::Pause),
                    Some("clear") => Some(GoalControl::Clear),
                    _ => None,
                };
                let resume_goal = goal_objective.as_deref() == Some("resume");
                let params = StartParams {
                    thread,
                    workspace,
                    driver,
                    model,
                    prompt,
                    workspace_attachment_paths: attachment_paths,
                    goal_objective: goal_objective.filter(|_| !resume_goal && goal_control.is_none()),
                    goal_control,
                    resume_goal: resume_goal.then_some(true),
                    linked_directories,
                    runtime_mode: config.as_ref()
                        .filter(|value| value["provider"] == "claude" && value["requiresToolApprovals"] == true)
                        .map(|_| "approval-required".to_owned()),
                    provider_events: config.as_ref().map(|_| true),
                    checkpoint_alias_prefix: config.as_ref().map(|_| {
                        format!("refs/conductor-checkpoints/session-{chat}-turn-{turn}")
                    }),
                    interaction_mode: config
                        .as_ref()
                        .and_then(|config| config["collaborationMode"].as_str())
                        .map(str::to_owned),
                    fast_mode: config.as_ref().and_then(|config| config["fastMode"].as_bool()),
                    reasoning_effort: config
                        .as_ref()
                        .and_then(|config| config["thinkingLevel"].as_str())
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned),
                    ..Default::default()
                };
                let result = self.write(
                    Write::Turn,
                    &turn,
                    TURN_START,
                    params.to_value(),
                    json!({"chat":chat,"user_message":user_message,"config":config}),
                )?;
                Ok(Mapped::Turn {
                    thread: id_at(&result, "/thread")?,
                    rca_turn: id_at(&result, "/turn")?,
                })
            }
            Operation::Steer { rpc_id, chat, user_message, prompt } => {
                let Some(mapped) = self.state.result(Write::Chat, &chat)? else {
                    return Ok(Mapped::Forward);
                };
                let thread = id_at(&mapped, "/thread/id")?;
                let key = json!([chat, user_message]).to_string();
                let turn = match self.state.result(Write::Steer, &key)? {
                    Some(receipt) => id_at(&receipt, "/turn")?,
                    None => self.state.active_turn(&chat, &thread)?
                        .ok_or("Conductor chat has no active RCA turn to steer")?,
                };
                let params = SteerParams {
                    thread,
                    turn: Some(turn),
                    prompt: Some(prompt),
                    client_message_id: Some(user_message),
                    ..Default::default()
                };
                self.write(Write::Steer, &key, TURN_STEER, params.to_value(), Value::Null)?;
                Ok(rpc_id.map_or(Mapped::Reply(Value::Null), |id| Mapped::SidecarReply(id, json!({}))))
            }
            Operation::QuestionReply { id, answers } => {
                let key = id.to_string();
                let target = self.state.request_target(id)?
                    .filter(|target| target.question)
                    .ok_or("Unknown Conductor question")?;
                if !target.pending && self.state.result(Write::InputReply, &key)?.is_none() {
                    return Err("Conductor question is no longer pending".into());
                }
                if let (Some(expected), Some(answers)) = (target.question_count, answers.as_ref()) {
                    if answers.len() != expected {
                        return Err("Answers do not match the Conductor question".into());
                    }
                }
                let (method, params) = match answers {
                    Some(answers) => (INPUT_ANSWER, InputAnswerParams {
                        thread: target.thread, request: target.request, answer: InputAnswer::Form(answers),
                    }.to_value()),
                    None => (INPUT_DISMISS, InputDismissParams {
                        thread: target.thread, request: target.request,
                    }.to_value()),
                };
                self.write(Write::InputReply, &key, method, params, Value::Null)?;
                Ok(Mapped::Reply(Value::Null))
            }
            Operation::ApprovalReply { id, decision, plan } => {
                let key = id.to_string();
                let target = self.state.request_target(id)?
                    .filter(|target| !target.question && plan == target.plan)
                    .ok_or("Unknown Conductor approval")?;
                if !target.pending && self.state.result(Write::ApprovalReply, &key)?.is_none() {
                    return Err("Conductor approval is no longer pending".into());
                }
                let params = ApprovalAnswerParams {
                    thread: target.thread,
                    approval: target.request,
                    decision,
                };
                self.write(Write::ApprovalReply, &key, APPROVAL_ANSWER, params.to_value(), Value::Null)?;
                Ok(Mapped::Reply(Value::Null))
            }
            Operation::Cancel { chat, turn } => {
                let Some(mapped) = self.state.result(Write::Chat, &chat)? else {
                    return Ok(Mapped::Forward);
                };
                let thread = id_at(&mapped, "/thread/id")?;
                let turn = turn.ok_or("Conductor cancel did not identify a turn")?;
                let started = self.mapping(Write::Turn, &turn)?;
                if started["thread"].as_str() != Some(&thread) {
                    return Err("Conductor cancel names a turn from a different chat".into());
                }
                let params = InterruptParams {
                    thread,
                    turn: Some(id_at(&started, "/turn")?),
                };
                self.write(Write::Cancel, &turn, TURN_INTERRUPT, params.to_value(), Value::Null)?;
                Ok(Mapped::Reply(Value::Null))
            }
            Operation::Rollback { chat, session, count, rpc_id, invoke_id } => {
                let Some(mapped) = self.state.result(Write::Chat, &chat)? else {
                    return Ok(Mapped::Forward);
                };
                let thread = id_at(&mapped, "/thread/id")?;
                let key = json!([chat, session, invoke_id, rpc_id]).to_string();
                if let Some(receipt) = self.state.result(Write::Rollback, &key)? {
                    if receipt["count"] != count {
                        return Err("Conductor rollback was repeated with a different turn count".into());
                    }
                    return Ok(Mapped::SidecarReply(rpc_id, Value::Null));
                }
                let events = self.history_events(&thread)?;
                let turns: Vec<_> = live_events(&events)
                    .filter(|event| event.kind == "turn.started")
                    .filter_map(|event| event.turn.as_deref())
                    .collect();
                let retained = count.checked_add(1).and_then(|offset| turns.len().checked_sub(offset))
                    .and_then(|index| turns.get(index))
                    .ok_or("Conductor rollback has no target in RCA history")?;
                let tip = turns.last().ok_or("Conductor rollback has no RCA turns")?;
                let params = json!({"thread":thread,"turn":retained,"restore_files":false,
                                    "codex":{"session":session,"expected_tip":tip}});
                let request = json!({"params":params,"count":count});
                match self.state.claim(Write::Rollback, &key, &request)? {
                    Claim::Acquired => {
                        self.agent.call(THREAD_ROLLBACK, params)?;
                        self.state.complete(Write::Rollback, &key, &json!({"count":count}), &Value::Null)?;
                    }
                    Claim::Completed(_) => {}
                    Claim::Pending => return Err("Conductor rollback is awaiting its RCA outcome".into()),
                    Claim::Conflict => return Err("Conflicting duplicate Conductor rollback".into()),
                }
                Ok(Mapped::SidecarReply(rpc_id, Value::Null))
            }
            Operation::ContextUsage { chat, rpc_id } => {
                let Some(mapping) = self.state.result(Write::Chat, &chat)? else {
                    return Ok(Mapped::Forward);
                };
                let thread = id_at(&mapping, "/thread/id")?;
                let events = self.history_events(&thread)?;
                let result = crate::domain::wire::codex_usage(&chat, live_events(&events))?;
                Ok(Mapped::SidecarReply(rpc_id, result))
            }
            Operation::History {
                chat,
                limit,
                offset,
            } => {
                let thread = self.mapped_id(Write::Chat, chat, "/thread/id")?;
                let identities = self.state.history_identities(chat)?;
                let rows = if identities
                    .values()
                    .any(|identity| identity.provider_config.is_some())
                {
                    let events = self.history_events(&thread)?;
                    event_rows(chat, &thread, &identities, &events)?
                } else {
                    let result = self
                        .agent
                        .call(THREAD_TRANSCRIPT, TranscriptParams { thread }.to_value())?;
                    let transcript: TranscriptResult = serde_json::from_value(result)
                        .map_err(|e| format!("Invalid RCA transcript: {e}"))?;
                    transcript_rows(chat, &transcript, &identities)
                };
                Ok(Mapped::Reply(Value::Array(
                    rows.into_iter().skip(offset).take(limit).collect(),
                )))
            }
            Operation::Native => Ok(Mapped::Forward),
        }
    }

    fn history_events(&mut self, thread: &str) -> Result<Vec<Event>, String> {
        let mut params = HistoryParams {
            thread: thread.into(),
            limit: Some(200),
            include_created_at: Some(true),
            ..Default::default()
        };
        let mut events = Vec::new();
        let mut snapshot_end = None;
        loop {
            let result = self.agent.call(THREAD_HISTORY, params.to_value())?;
            let page: HistoryResult =
                serde_json::from_value(result).map_err(|e| format!("Invalid RCA history: {e}"))?;
            let end = *snapshot_end.get_or_insert(page.last_seq);
            let page_events = page.events().map_err(|e| e.to_string())?;
            let last = page_events
                .last()
                .map_or(params.after_seq, |event| event.seq);
            events.extend(page_events.into_iter().take_while(|event| event.seq <= end));
            if !page.more || last >= end {
                return Ok(events);
            }
            if last <= params.after_seq {
                return Err("RCA history page did not advance".into());
            }
            params.after_seq = last;
        }
    }

    fn mapped_id(&self, kind: Write, id: &str, pointer: &str) -> Result<String, String> {
        id_at(&self.mapping(kind, id)?, pointer)
    }

    fn mapping(&self, kind: Write, id: &str) -> Result<Value, String> {
        self.state.result(kind, id)?
            .ok_or_else(|| format!("Conductor {kind:?} has no RCA mapping"))
    }

    fn write(
        &mut self,
        kind: Write,
        id: &str,
        method: Method,
        params: Value,
        context: Value,
    ) -> Result<Value, String> {
        let mut request = params.clone();
        let request_context = if kind == Write::Turn {
            if let Some(fields) = request.as_object_mut() {
                fields.remove("provider_events");
                fields.remove("reasoning_effort");
                fields.remove("interaction_mode");
                fields.remove("fast_mode");
                fields.remove("checkpoint_alias_prefix");
            }
            json!({"user_message": context["user_message"]})
        } else {
            context.clone()
        };
        let claim = self.state.claim(
            kind,
            id,
            &json!({"params":request,"context":request_context}),
        )?;
        match claim {
            Claim::Acquired => {
                let result = self.agent.call(method, params)?;
                self.state.complete(kind, id, &result, &context)?;
                Ok(result)
            }
            Claim::Completed(result) => Ok(result),
            Claim::Conflict => Err(format!("Conflicting duplicate Conductor {kind:?}")),
            Claim::Pending => Err(format!("Conductor {kind:?} is awaiting its RCA outcome")),
        }
    }
}

fn id_at(result: &Value, path: &str) -> Result<String, String> {
    result
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("RCA response omitted {path}"))
}

#[cfg(test)]
mod tests {
    use super::super::ports::{HistoryIdentity, RequestTarget};
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Calls(Vec<Value>);

    impl Agent for Calls {
        fn call(&mut self, _: Method, params: Value) -> Result<Value, String> {
            self.0.push(params);
            Ok(json!({"path":"/work/tree"}))
        }
    }

    /// Remembers one request, the way the store does: the same one again is answered from it, another one is a conflict.
    #[derive(Default)]
    struct OneRequest(Option<(Value, Option<Value>)>);

    impl State for OneRequest {
        fn claim(&mut self, _: Write, _: &str, request: &Value) -> Result<Claim, String> {
            match &self.0 {
                None => {
                    self.0 = Some((request.clone(), None));
                    Ok(Claim::Acquired)
                }
                Some((known, _)) if known != request => Ok(Claim::Conflict),
                Some((_, Some(result))) => Ok(Claim::Completed(result.clone())),
                Some((_, None)) => Ok(Claim::Pending),
            }
        }
        fn complete(&mut self, _: Write, _: &str, result: &Value, _: &Value) -> Result<(), String> {
            if let Some((_, slot)) = &mut self.0 {
                *slot = Some(result.clone());
            }
            Ok(())
        }
        fn result(&self, _: Write, _: &str) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn request_target(&self, _: i64) -> Result<Option<RequestTarget>, String> {
            Ok(None)
        }
        fn active_turn(&self, _: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn history_identities(&self, _: &str) -> Result<HashMap<String, HistoryIdentity>, String> {
            Ok(HashMap::new())
        }
    }

    fn workspace<'a>(project: &'a str, branch: &'a str) -> Operation<'a> {
        Operation::Workspace { id: "w1", project, name: "tree", branch, base: Some("main"), path: "/work/tree" }
    }

    #[test]
    fn a_repeated_request_reaches_the_agent_once_and_a_changed_one_is_refused() {
        // Given a mapper over an agent and an empty store
        let (mut agent, mut state) = (Calls::default(), OneRequest::default());
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "p1", repository: "repo" };
        // When the same workspace is asked for twice, and then with another branch under the same id
        let answers = [mapper.handle(workspace("p1", "a")), mapper.handle(workspace("p1", "a")), mapper.handle(workspace("p1", "b"))];
        // Then the first two are forwarded, the third is a conflict, and the agent saw one request
        assert_eq!(answers[..2], [Ok(Mapped::Forward), Ok(Mapped::Forward)]);
        assert!(answers[2].as_ref().unwrap_err().contains("Conflicting duplicate"), "{answers:?}");
        assert_eq!(agent.0, [json!({"workspace":"repo","worktree":"tree","branch":"a","base":"main"})]);
    }

    #[test]
    fn a_workspace_of_another_project_never_reaches_the_agent() {
        // Given a mapper configured for one project
        let (mut agent, mut state) = (Calls::default(), OneRequest::default());
        let mut mapper = Mapper { agent: &mut agent, state: &mut state, project: "p1", repository: "repo" };
        // When a workspace of another project is asked for
        let answer = mapper.handle(workspace("p2", "a"));
        // Then it is refused before anything is asked or stored
        assert!(answer.unwrap_err().contains("no configured RCA repository"));
        assert!(agent.0.is_empty() && state.0.is_none());
    }
}
