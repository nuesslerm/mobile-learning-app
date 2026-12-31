use super::executor::{read, relay, routed};
use super::ports::Refusal;
use agent_api_catalog::{SessionsParams, SessionsResult, VaultSession};
use rca_exec_channel::Executors;
use serde_json::json;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Lists the sessions the agent CLIs keep in an executor's own home, as its `session_scan` found them.
pub struct ListSessions(pub SessionsParams);

impl Message for ListSessions {
    type Output = SessionsResult;
    type Error = Refusal;
}

pub struct ListSessionsHandler {
    executors: Arc<dyn Executors>,
}

impl ListSessionsHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<ListSessions> for ListSessionsHandler {
    async fn handle(&self, ListSessions(p): ListSessions) -> Result<SessionsResult, Refusal> {
        let route = routed(self.executors.as_ref(), p.executor.as_deref())?;
        let mut args = json!({});
        if let Some(agents) = &p.agents {
            args["agents"] = json!(agents);
        }
        if let Some(limit) = p.limit {
            args["limit"] = json!(limit);
        }
        let found: exec_fs::SessionsFound = read(route.channel.call(exec_fs::SESSION_SCAN, args).await.map_err(relay)?.result)?;
        let sessions = found.sessions.into_iter().map(|s| VaultSession { agent: s.agent, session_id: s.session_id, path: s.path, title: s.title, cwd: s.cwd, branch: s.branch, model: s.model, created_at: s.created_at, updated_at: s.updated_at, modified_ms: s.modified_ms, message_count: s.message_count, first_prompt: s.first_prompt, last_prompt: s.last_prompt }).collect();
        Ok(SessionsResult { executor: route.executor, sessions, truncated: found.truncated })
    }
}
