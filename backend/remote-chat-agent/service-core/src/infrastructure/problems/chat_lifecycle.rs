use crate::application::problems::archive_problem::{ArchiveProblem, ArchiveProblemHandler};
use crate::application::problems::delete_problem::{DeleteProblem, DeleteProblemHandler};
use crate::application::problems::Problems;
use crate::domain::library::chats;
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_group_agent::AgentLifecycleGroup;
use std::sync::Arc;
use super::group::response;
use use_case::blocking::UseCase;

/// `agent.lifecycle` with the reader's threads in it: one archived or deleted takes its whole problem along.
pub struct ChatLifecycle(
    pub Arc<AgentLifecycleGroup>,
    pub Arc<Problems>,
);

#[async_trait]
impl Group for ChatLifecycle {
    fn name(&self) -> GroupName {
        self.0.name()
    }
    fn methods(&self) -> &[Served] {
        self.0.methods()
    }
    async fn handle(&self, call: Call<'_>) -> Response {
        use agent_api_agent::lifecycle::{THREAD_ARCHIVE, THREAD_DELETE, THREAD_SEARCH};
        if call.method == THREAD_SEARCH {
            let mut response = call.answered_by(self.0.as_ref()).await;
            if let Response::Result { result, .. } = &mut response {
                if let Some(matches) = result["matches"].as_array_mut() {
                    chats::decorate(&self.1.lock(), matches, "thread");
                }
            }
            return response;
        }
        if call.method != THREAD_ARCHIVE && call.method != THREAD_DELETE {
            return call.answered_by(self.0.as_ref()).await;
        }
        let thread = call.params["thread"].as_str().unwrap_or_default();
        let target = self
            .1
            .lock()
            .answers
            .iter()
            .find(|a| a.thread == thread)
            .map(|a| a.id.clone());
        let Some(id) = target else {
            return call.answered_by(self.0.as_ref()).await;
        };
        let delete = call.method == THREAD_DELETE;
        let archived = call.params["archived"].as_bool().unwrap_or(true);
        let already = Some(thread.to_owned());
        let reply = call.answered_by(self.0.as_ref()).await;
        if let Response::Result {
            id: request_id,
            result,
        } = &reply
        {
            if delete && result["deleted"] != true {
                return reply;
            }
            let told = if delete {
                UseCase::bind(DeleteProblemHandler::new(&self.1)).run(DeleteProblem { id, already })
            } else {
                UseCase::bind(ArchiveProblemHandler::new(&self.1)).run(ArchiveProblem { id, archived, already })
            };
            if let Err(error) = told {
                return response(request_id.clone(), Err(error));
            }
        }
        reply
    }
}
