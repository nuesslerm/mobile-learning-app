use super::{not_found, Clones};
use crate::application::refusal::Refused;
use agent_api_hosted::clone::CloneRef;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Says how a clone stands.
pub struct ShowClone(pub CloneRef);

impl Message for ShowClone {
    type Output = Value;
    type Error = Refused;
}

pub struct ShowCloneHandler {
    clones: Arc<Clones>,
}

impl ShowCloneHandler {
    pub fn new(clones: Arc<Clones>) -> Self {
        Self { clones }
    }
}

impl Handler<ShowClone> for ShowCloneHandler {
    async fn handle(&self, ShowClone(r): ShowClone) -> Result<Value, Refused> {
        self.clones.latest(&r.workspace, &r.clone).ok_or_else(|| not_found(&r.clone))
    }
}
