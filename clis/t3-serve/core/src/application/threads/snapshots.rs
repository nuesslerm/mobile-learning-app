//! The shell, the projects and a thread as they are now, whole or as the start of a subscription.
use crate::application::access::gates::EnvironmentRequest;
use crate::application::core::{Core, Refusal};
use crate::domain::state::is_deleted;
use serde_json::{Value, json};
use std::convert::Infallible;
use t3_contracts::time::iso;
use use_case::blocking::{Handler, Message};

/// `GET /api/orchestration/shell`: the shell snapshot as the stream's first frame holds it.
pub struct ReadShell<'a>(pub &'a EnvironmentRequest<'a>);

impl Message for ReadShell<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadShell<'_>> for Core {
    fn handle(&mut self, ReadShell(request): ReadShell<'_>) -> Result<Value, Refusal> {
        self.environment_gate("shellSnapshot", request)?;
        Ok(self.engine().read(|state| state.shell_snapshot()["snapshot"].clone()))
    }
}

/// `GET /api/projects`: the live projects, as `projects.mutate` answers a row, behind the bearer and `orchestration:read`.
pub struct ReadProjects<'a>(pub Option<&'a str>);

impl Message for ReadProjects<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadProjects<'_>> for Core {
    fn handle(&mut self, ReadProjects(authorization): ReadProjects<'_>) -> Result<Value, Refusal> {
        self.read_gate("projectsSnapshot", authorization)?;
        let projects = self.engine().read(|state| state.projects.iter().filter(|(_, p)| !is_deleted(p)).filter_map(|(id, _)| state.project_row(id)).collect::<Vec<_>>());
        Ok(json!({"projects": projects, "updatedAt": iso(self.0.clock.now_ms())}))
    }
}

/// `GET /api/orchestration/threads/:threadId/bounded`: the thread's projection whole, which is no bigger than a window of it here.
pub struct ReadThread<'a> {
    pub request: &'a EnvironmentRequest<'a>,
    pub thread: &'a str,
    pub include_layout: bool,
}

impl Message for ReadThread<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadThread<'_>> for Core {
    fn handle(&mut self, ReadThread { request, thread, include_layout }: ReadThread<'_>) -> Result<Value, Refusal> {
        self.environment_gate("threadBoundedSnapshot", request)?;
        self.discover_reader_thread(thread)?;
        self.sync_thread(thread);
        self.engine().read(|state| {
            let projection = state.thread_projection(thread)?;
            let mut result = json!({"snapshotSequence": state.last_sequence, "projection": projection, "hasMoreHistory": false});
            if include_layout {
                if let Some(root) = projection["thread"]["projectId"].as_str().and_then(|id| state.projects.get(id)).and_then(|row| row["workspaceRoot"].as_str()) {
                    result["rcaProjectRoot"] = json!(root);
                }
                result["rcaToolTextOffsets"] = state.entities.get(thread).map_or_else(|| json!({}), |e| json!(e.tool_text_offsets));
            }
            Some(result)
        }).ok_or_else(|| self.history_refusal("threadBoundedSnapshot", crate::domain::history::HistoryError::ThreadNotFound))
    }
}

/// The first frames of a subscription and the sequence live events follow from.
type Start = (Vec<Value>, u64);

/// `orchestration.subscribeShell`: the shell, or the frames after the sequence the client has.
pub struct FollowShell {
    pub after: Option<u64>,
}

impl Message for FollowShell {
    type Output = Start;
    type Error = String;
}

impl Handler<FollowShell> for Core {
    fn handle(&mut self, FollowShell { after }: FollowShell) -> Result<Start, String> {
        self.engine().shell_start(after)
    }
}

/// `orchestration.subscribeThread`: the thread, or its events after the sequence the client has.
pub struct FollowThread<'a> {
    pub thread: &'a str,
    pub after: Option<u64>,
}

impl Message for FollowThread<'_> {
    type Output = Start;
    type Error = String;
}

impl Handler<FollowThread<'_>> for Core {
    fn handle(&mut self, FollowThread { thread, after }: FollowThread<'_>) -> Result<Start, String> {
        self.engine().thread_start(thread, after)
    }
}

/// `orchestration.getThreadProjection`; none for a thread this server does not have.
pub struct ReadProjection<'a>(pub &'a str);

impl Message for ReadProjection<'_> {
    type Output = Option<Value>;
    type Error = Infallible;
}

impl Handler<ReadProjection<'_>> for Core {
    fn handle(&mut self, ReadProjection(thread): ReadProjection<'_>) -> Result<Option<Value>, Infallible> {
        Ok(self.engine().thread_projection(thread))
    }
}
