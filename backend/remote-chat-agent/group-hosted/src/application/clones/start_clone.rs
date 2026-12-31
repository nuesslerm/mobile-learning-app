use super::Clones;
use crate::application::refusal::{channel_of, refuse, Refused};
use agent_api_hosted as api;
use agent_api_proto::{code, text};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Starts a clone at the workspace's executor and answers at once with its id; the executor's clone runs on.
pub struct StartClone {
    pub workspace: String,
    pub params: Value,
}

impl Message for StartClone {
    type Output = Value;
    type Error = Refused;
}

pub struct StartCloneHandler {
    executors: Arc<dyn Executors>,
    clones: Arc<Clones>,
}

impl StartCloneHandler {
    pub fn new(executors: Arc<dyn Executors>, clones: Arc<Clones>) -> Self {
        Self { executors, clones }
    }
}

impl Handler<StartClone> for StartCloneHandler {
    async fn handle(&self, StartClone { workspace, params }: StartClone) -> Result<Value, Refused> {
        let mut args = api::executor_args(&api::clone::SPECS[0], exec_hosted::REPO_CLONE, &params);
        let repo = text(&args, "repo").ok_or_else(|| refuse(code::INVALID_PARAMS, "repo is required"))?.to_string();
        if text(&args, "dest").is_none() {
            return Err(refuse(code::INVALID_PARAMS, "dest is required"));
        }
        if args.get("provider").is_none() {
            args["provider"] = json!("github");
        }
        let channel = channel_of(&self.executors, &workspace)?;
        let id = self.clones.start(&workspace, channel, args, repo.clone());
        Ok(json!({"workspace": workspace, "clone": id, "repo": repo, "state": "running"}))
    }
}
