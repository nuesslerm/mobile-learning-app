use crate::application::failure::Failure;
use exec_proto::Code;
use rca_exec_channel::remote::ExecutorChannel;
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;

/// The channel of a workspace's executor and the worktree git acts in there.
pub(crate) struct Worktree {
    channel: Arc<dyn ExecutorChannel>,
    worktree: Option<String>,
}

impl Worktree {
    pub(crate) fn of(executors: &dyn Executors, workspace: &str) -> Result<Worktree, Failure> {
        let channel = executors.get(workspace).ok_or_else(|| Failure::new(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {workspace}")))?;
        let place = executors.place(workspace);
        if place.worktree.is_none() && place.prefix.is_some() {
            return Err(Failure::new(Code::InvalidArgs.as_str(), format!("git is not served for workspace {workspace}: it is a directory inside the repository, and git acts on the repository root")));
        }
        Ok(Worktree { channel, worktree: place.worktree })
    }

    pub(crate) async fn ask(&self, action: &str, mut args: Value) -> Result<Value, Failure> {
        if let Some(worktree) = &self.worktree {
            args["worktree"] = json!(worktree);
        }
        Ok(self.channel.call(action, args).await?.result)
    }
}
