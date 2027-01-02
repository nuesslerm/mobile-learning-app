//! What the groups of the thread surface share, so a turn one of them starts is one the others can steer, stop and queue after; and the tools
//! the service itself answers a running turn's CLI with.
use async_trait::async_trait;
use crate::application::ports::McpEndpoint;
use crate::application::ports::engine::ThreadEngine;
use crate::application::ports::gateway::{NoGateway, TurnGateway};
use crate::application::ports::launcher::CliLauncher;
use crate::application::requests::ask_approval::{AskApproval, AskApprovalHandler};
use crate::application::requests::ask_user::{AskUser, AskUserHandler};
use crate::application::requests::tool_result::content;
use crate::application::runner::TurnRunner;
use rca_cli_driver::infrastructure::sessions::Sessions;
use rca_exec_channel::Executors;
use rca_exec_channel::mcp::{ServiceTools, APPROVAL_PROMPT, ASK_USER};
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub struct Runner {
    turns: Arc<TurnRunner>,
    ask_approval: UseCase<AskApproval>,
    ask_user: UseCase<AskUser>,
}

impl Runner {
    pub fn new(engine: Arc<dyn ThreadEngine>, executors: Arc<dyn Executors>, launcher: Arc<dyn CliLauncher>, mcp: Arc<dyn McpEndpoint>) -> Arc<Runner> {
        Self::with_gateway(engine, executors, launcher, mcp, Arc::new(NoGateway))
    }

    /// A runner whose turns go through `gateway` when it routes them.
    pub fn with_gateway(engine: Arc<dyn ThreadEngine>, executors: Arc<dyn Executors>, launcher: Arc<dyn CliLauncher>, mcp: Arc<dyn McpEndpoint>, gateway: Arc<dyn TurnGateway>) -> Arc<Runner> {
        let turns = TurnRunner::new(engine, executors, launcher, mcp, gateway);
        Arc::new(Runner { ask_approval: UseCase::bind(AskApprovalHandler::new(turns.clone())), ask_user: UseCase::bind(AskUserHandler::new(turns.clone())), turns })
    }

    pub(super) fn turns(&self) -> Arc<TurnRunner> {
        Arc::clone(&self.turns)
    }

    pub fn engine(&self) -> &Arc<dyn ThreadEngine> {
        self.turns.engine()
    }

    /// The live sessions of the CLIs that stay up between turns: how long an idle one is kept is set on it.
    pub fn sessions(&self) -> &Arc<Sessions> {
        self.turns.sessions()
    }
}

#[async_trait]
impl ServiceTools for Runner {
    async fn call(&self, thread: &str, tool: &str, args: &Value) -> Value {
        let (thread, args) = (thread.to_string(), args.clone());
        let asked = match tool {
            APPROVAL_PROMPT => self.ask_approval.run(AskApproval { thread, args }).await,
            ASK_USER => self.ask_user.run(AskUser { thread, args }).await,
            other => Ok(content(format!("this service answers no tool {other}"), true)),
        };
        let Ok(result) = asked;
        result
    }

    fn admits(&self, thread: &str, token: &str) -> bool {
        self.turns.admits_mcp(thread, token)
    }
}
