//! The `git.ai` sub-group: a commit message for a change, and the title, body and draft flag of a branch's pull request, written by a model.
use crate::application::failure::Failure;
use crate::application::git_ai::write_commit_message::{WriteCommitMessage, WriteCommitMessageHandler};
use crate::application::git_ai::write_pull_request_fields::{PullRequestFields, WritePullRequestFields, WritePullRequestFieldsHandler};
use crate::application::ports::ModelApi;
use crate::domain::prompts::Completed;
use agent_api_git::ai::{self, GenerateParams, PullRequestParams};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const GIT_AI_SERVED: [Served; 2] = [
    Served::service(ai::GENERATE_COMMIT_MESSAGE, &[exec_git::GIT_DIFF]),
    Served::service(ai::GENERATE_PULL_REQUEST_FIELDS, &[exec_git::GIT_COMPARE, exec_git::GIT_DIFF]),
];

pub struct GitAiGroup {
    commit_message: UseCase<WriteCommitMessage>,
    pull_request: UseCase<WritePullRequestFields>,
}

impl GitAiGroup {
    pub fn new(executors: Arc<dyn Executors>, models: Arc<dyn ModelApi>) -> GitAiGroup {
        GitAiGroup { commit_message: UseCase::bind(WriteCommitMessageHandler::new(executors.clone(), models.clone())), pull_request: UseCase::bind(WritePullRequestFieldsHandler::new(executors, models)) }
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Failure> {
        if call.method == ai::GENERATE_PULL_REQUEST_FIELDS {
            let PullRequestFields { base, title, body, draft, model } = self.pull_request.run(WritePullRequestFields(PullRequestParams::parse(call.params)?)).await?;
            return Ok(ai::pull_request_result(&base, &title, &body, draft, &model));
        }
        let Completed { text, model } = self.commit_message.run(WriteCommitMessage(GenerateParams::parse(call.params)?)).await?;
        Ok(ai::generate_result(&text, &model))
    }
}

#[async_trait]
impl Group for GitAiGroup {
    fn name(&self) -> GroupName {
        ai::GROUP
    }

    fn methods(&self) -> &[Served] {
        &GIT_AI_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        match self.answer(&call).await {
            Ok(result) => Response::result(call.id, result),
            Err(Failure { code, message }) => Response::error(call.id, &code, message),
        }
    }
}
