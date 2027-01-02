use crate::domain::table;
use agent_api_catalog::{Model, ModelsParams, ModelsResult};
use std::convert::Infallible;
use use_case::{Handler, Message};

/// Lists the models and modes of a driver, opencode's with the ones the service was configured with.
pub struct ListModels(pub ModelsParams);

impl Message for ListModels {
    type Output = ModelsResult;
    type Error = Infallible;
}

pub struct ListModelsHandler {
    opencode_models: Vec<Model>,
}

impl ListModelsHandler {
    pub fn new(opencode_models: Option<&str>) -> Self {
        Self { opencode_models: table::configured_opencode_models(opencode_models) }
    }
}

impl Handler<ListModels> for ListModelsHandler {
    async fn handle(&self, ListModels(p): ListModels) -> Result<ModelsResult, Infallible> {
        let mut catalog = table::for_driver(&p.driver);
        if p.driver == "opencode" {
            catalog.models.extend_from_slice(&self.opencode_models);
        }
        Ok(catalog)
    }
}
