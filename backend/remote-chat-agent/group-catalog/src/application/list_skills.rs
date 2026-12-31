use super::executor::scan;
use super::ports::Refusal;
use agent_api_catalog::{SkillsParams, SkillsResult};
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Lists the skills of a workspace and of its executor's home.
pub struct ListSkills(pub SkillsParams);

impl Message for ListSkills {
    type Output = SkillsResult;
    type Error = Refusal;
}

pub struct ListSkillsHandler {
    executors: Arc<dyn Executors>,
}

impl ListSkillsHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<ListSkills> for ListSkillsHandler {
    async fn handle(&self, ListSkills(p): ListSkills) -> Result<SkillsResult, Refusal> {
        scan(self.executors.as_ref(), &p.workspace, ".", p.dirs.as_deref(), p.home_dirs.as_deref()).await
    }
}
