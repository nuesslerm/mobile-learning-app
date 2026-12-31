use crate::application::ask::{Answer, AskFailure, AskModel, AskModelHandler};
use super::runs::OneShotRuns;
use std::sync::Arc;
use use_case::UseCase;

/// Asks a model one question through the ladder.
#[derive(Clone)]
pub struct Ask(Arc<UseCase<AskModel>>);

impl Ask {
    pub fn new(runs: &OneShotRuns) -> Self {
        Self(Arc::new(UseCase::bind(AskModelHandler::new(runs.run_once()))))
    }

    pub async fn ask(&self, question: AskModel) -> Result<Answer, AskFailure> {
        self.0.run(question).await
    }

    pub(super) fn use_case(&self) -> Arc<UseCase<AskModel>> {
        self.0.clone()
    }
}
