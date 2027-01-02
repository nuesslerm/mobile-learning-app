use crate::application::problems::continue_problem::{ContinueProblem, ContinueProblemHandler};
use crate::application::problems::Problems;
use crate::domain::library::chats;
use agent_api_agent::{StartParams, TURN_START};
use agent_api_proto::{code, GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_group_agent::AgentThreadsGroup;
use serde_json::json;
use std::sync::Arc;
use super::group::response;
use use_case::blocking::UseCase;

/// `agent.threads` with the reader's threads in it: a turn started on one is the next question of its problem.
pub struct ChatThreads(pub Arc<AgentThreadsGroup>, pub Arc<Problems>);

#[async_trait]
impl Group for ChatThreads {
    fn name(&self) -> GroupName {
        self.0.name()
    }
    fn methods(&self) -> &[Served] {
        self.0.methods()
    }
    async fn handle(&self, call: Call<'_>) -> Response {
        if call.method == agent_api_agent::THREAD_HISTORY {
            let thread = call.params["thread"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            let mut response = call.answered_by(self.0.as_ref()).await;
            if let Response::Result { result, .. } = &mut response {
                if result["more"] == false {
                    if let Some(turns) = chats::settled_turns(&self.1.lock(), &thread) {
                        result["readerTurns"] = json!(turns);
                    }
                }
            }
            return response;
        }
        if call.method == agent_api_agent::THREAD_LIST {
            let mut response = call.answered_by(self.0.as_ref()).await;
            if let Response::Result { result, .. } = &mut response {
                if let Some(rows) = result["threads"].as_array_mut() {
                    chats::decorate(&self.1.lock(), rows, "id");
                }
            }
            return response;
        }
        if call.method == TURN_START {
            let p = match StartParams::parse(call.params) {
                Ok(p) => p,
                Err(e) => return e.response(call.id),
            };
            if self.1.lock().tip(&p.thread).is_some() {
                if p.attachments.is_some_and(|ids| !ids.is_empty())
                    || !p.workspace_attachment_paths.is_empty()
                {
                    return Response::error(
                        call.id,
                        code::INVALID_PARAMS,
                        "Use problem.capture for screenshots",
                    );
                }
                let asked = ContinueProblem { thread: p.thread, message: None, text: p.prompt };
                return response(call.id, UseCase::bind(ContinueProblemHandler::new(&self.1)).run(asked));
            }
        }
        call.answered_by(self.0.as_ref()).await
    }
}
