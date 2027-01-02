use agent_api_agent::{GoalControl, StartParams, StartResult};
use crate::application::ports::staging::AttachmentStaging;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::runner::{Known, TurnInput};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Runs an agent CLI on the thread, whose file and shell tools are off and whose only tool server runs at the thread's workspace host; what
/// the CLI does becomes the thread's events.
pub struct StartTurn(pub StartParams);

impl Message for StartTurn {
    type Output = StartResult;
    type Error = Refusal;
}

pub struct StartTurnHandler {
    runner: Arc<TurnRunner>,
    staging: Option<Arc<dyn AttachmentStaging>>,
}

impl StartTurnHandler {
    /// `staging` places what `attachments` names in the workspace before the CLI starts; without one a turn that names any is refused.
    pub fn new(runner: Arc<TurnRunner>, staging: Option<Arc<dyn AttachmentStaging>>) -> Self {
        Self { runner, staging }
    }
}

impl Handler<StartTurn> for StartTurnHandler {
    async fn handle(&self, StartTurn(p): StartTurn) -> Result<StartResult, Refusal> {
        if let Some(prefix) = &p.checkpoint_alias_prefix {
            exec_git::checkpoint_alias(&format!("{prefix}-start"))
                .map_err(|why| Refusal::invalid(why.message))?;
        }
        let ids = p.attachments.clone().unwrap_or_default();
        if !ids.is_empty() && self.staging.is_none() {
            return Err(Refusal::invalid("attachments are not served: this service lists no attachments group"));
        }
        self.runner.thread(&p.thread)?;
        self.runner.await_stopped(&p.thread).await;
        let thread = self.runner.thread(&p.thread)?;
        let goal_control = p.goal_control.map(|control| match control {
            GoalControl::Pause => rca_cli_driver::domain::GoalControl::Pause,
            GoalControl::Clear => rca_cli_driver::domain::GoalControl::Clear,
        });
        let input = TurnInput { workspace: p.workspace.clone(), driver: p.driver.clone(), model: p.model.clone(), prompt: p.prompt.clone(), runtime_mode: p.runtime_mode.clone(), interaction_mode: p.interaction_mode.clone(), provider_events: p.provider_events.unwrap_or(false), goal_objective: p.goal_objective.clone(), resume_goal: p.resume_goal.unwrap_or(false), goal_control, reasoning_effort: p.reasoning_effort.clone(), fast_mode: p.fast_mode };
        let mut prepared = self.runner.prepare(&p.thread, &Known::of(&thread), None, input)?;
        prepared.require_cli().await?;
        if let Some(staging) = self.staging.as_ref().filter(|_| !ids.is_empty()) {
            prepared.note_files(&ids, &staging.stage(&p.workspace, &ids).await?);
        }
        prepared.note_workspace_files(&p.workspace_attachment_paths);
        prepared.note_linked_directories(&p.linked_directories);
        prepared.checkpoint_alias_prefix = p.checkpoint_alias_prefix;
        let turn = prepared.launch().await?;
        Ok(StartResult { thread: p.thread, turn })
    }
}
