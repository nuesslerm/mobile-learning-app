use super::ports::{BlobStore, Refusal};
use agent_api_attachments::{code, message, GetParams, GetResult};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Reads a range of an attachment's bytes.
pub struct ReadAttachment(pub GetParams);

impl Message for ReadAttachment {
    type Output = GetResult;
    type Error = Refusal;
}

pub struct ReadAttachmentHandler {
    store: Arc<dyn BlobStore>,
}

impl ReadAttachmentHandler {
    pub fn new(store: Arc<dyn BlobStore>) -> Self {
        Self { store }
    }
}

impl Handler<ReadAttachment> for ReadAttachmentHandler {
    async fn handle(&self, ReadAttachment(p): ReadAttachment) -> Result<GetResult, Refusal> {
        let (view, bytes) = self.store.read(&p.id, p.offset(), p.length()).map_err(Refusal::unavailable)?.ok_or_else(|| Refusal::new(code::ATTACHMENT_NOT_FOUND, message::not_found(&p.id)))?;
        let read = bytes.len() as u64;
        Ok(GetResult { eof: p.offset().saturating_add(read) >= view.size_bytes, attachment: view, data: STANDARD.encode(&bytes), offset: p.offset(), bytes: read })
    }
}
