use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::ListResult;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The terminals of the workspace, those the executor kept while the service was away included.
pub struct ListTerminals {
    pub workspace: String,
}

impl Message for ListTerminals {
    type Output = ListResult;
    type Error = Refusal;
}

pub struct ListTerminalsHandler {
    terminals: Arc<Terminals>,
}

impl ListTerminalsHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<ListTerminals> for ListTerminalsHandler {
    async fn handle(&self, ListTerminals { workspace }: ListTerminals) -> Result<ListResult, Refusal> {
        self.terminals.adopt(&workspace).await?;
        Ok(ListResult { terminals: self.terminals.infos(&workspace), workspace })
    }
}
