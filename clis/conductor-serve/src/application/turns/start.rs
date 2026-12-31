use crate::application::exchange::{id_at, Exchange};
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::{GoalControl, StartParams, TURN_START};
use serde_json::{json, Value};
use std::path::Path;
use use_case::blocking::{Handler, Message};

pub struct StartTurn {
    pub chat: String,
    pub workspace: String,
    pub turn: String,
    pub user_message: String,
    pub driver: String,
    pub prompt: String,
    pub attachment_paths: Vec<String>,
    pub model: Option<String>,
    pub config: Option<Value>,
}

impl Message for StartTurn {
    type Output = Mapped;
    type Error = String;
}

pub struct StartTurnHandler<'a>(Exchange<'a>);

impl<'a> StartTurnHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<StartTurn> for StartTurnHandler<'_> {
    fn handle(&mut self, StartTurn { chat, workspace, turn, user_message, driver, prompt, mut attachment_paths, model, config }: StartTurn) -> Result<Mapped, String> {
        let thread = self.0.mapped_id(Write::Chat, &chat, "/thread/id")?;
        let mapped = self.0.mapping(Write::Workspace, &workspace)?;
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
        let result = self.0.write(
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
}
