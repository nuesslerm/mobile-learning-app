use super::ports::{BlobStore, Refusal};
use agent_api_attachments::{DeleteResult, IdParams};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Drops an attachment; an id that held none is no failure.
pub struct DeleteAttachment(pub IdParams);

impl Message for DeleteAttachment {
    type Output = DeleteResult;
    type Error = Refusal;
}

pub struct DeleteAttachmentHandler {
    store: Arc<dyn BlobStore>,
}

impl DeleteAttachmentHandler {
    pub fn new(store: Arc<dyn BlobStore>) -> Self {
        Self { store }
    }
}

impl Handler<DeleteAttachment> for DeleteAttachmentHandler {
    async fn handle(&self, DeleteAttachment(p): DeleteAttachment) -> Result<DeleteResult, Refusal> {
        let deleted = self.store.delete(&p.id).map_err(Refusal::unavailable)?;
        Ok(DeleteResult { id: p.id, deleted })
    }
}
