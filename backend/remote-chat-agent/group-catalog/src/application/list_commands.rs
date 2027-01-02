use super::executor::scan;
use super::ports::Refusal;
use agent_api_catalog::{skill_dirs, Command, CommandKind, CommandsParams, CommandsResult, Scope};
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Lists the driver's own commands (a headless CLI has none) and the skills it reads, a skill of the workspace hiding one of the same name in
/// the home.
pub struct ListCommands(pub CommandsParams);

impl Message for ListCommands {
    type Output = CommandsResult;
    type Error = Refusal;
}

pub struct ListCommandsHandler {
    executors: Arc<dyn Executors>,
}

impl ListCommandsHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<ListCommands> for ListCommandsHandler {
    async fn handle(&self, ListCommands(p): ListCommands) -> Result<CommandsResult, Refusal> {
        let mut commands: Vec<Command> = Vec::new();
        if let Some(workspace) = &p.workspace {
            let dirs = skill_dirs(&p.driver);
            let mut skills = scan(self.executors.as_ref(), workspace, p.path.as_deref().unwrap_or("."), None, None).await?.skills;
            skills.retain(|s| dirs.contains(&s.dir.as_str()));
            skills.sort_by_key(|s| (s.scope != Scope::Workspace, dirs.iter().position(|d| *d == s.dir)));
            for skill in skills {
                if commands.iter().all(|c| c.name != skill.name) {
                    commands.push(Command { name: skill.name, kind: CommandKind::Skill, description: skill.description, argument_hint: None, builtin: false, path: Some(skill.path) });
                }
            }
        }
        Ok(CommandsResult { driver: p.driver, commands })
    }
}
