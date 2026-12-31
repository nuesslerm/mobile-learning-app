use super::{not_found, Clones};
use crate::application::refusal::Refused;
use agent_api_hosted::clone::CloneRef;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Stops a running clone; one that had ended stays as it ended.
pub struct CancelClone(pub CloneRef);

impl Message for CancelClone {
    type Output = Value;
    type Error = Refused;
}

pub struct CancelCloneHandler {
    clones: Arc<Clones>,
}

impl CancelCloneHandler {
    pub fn new(clones: Arc<Clones>) -> Self {
        Self { clones }
    }
}

impl Handler<CancelClone> for CancelCloneHandler {
    async fn handle(&self, CancelClone(r): CancelClone) -> Result<Value, Refused> {
        let cancelled = self.clones.cancel(&r.workspace, &r.clone).ok_or_else(|| not_found(&r.clone))?;
        let mut answer = self.clones.latest(&r.workspace, &r.clone).unwrap_or(Value::Null);
        answer["cancelled"] = json!(cancelled);
        Ok(answer)
    }
}
