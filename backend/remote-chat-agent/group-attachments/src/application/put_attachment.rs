use super::ports::{BlobStore, Clock, Ids, Put, Refusal};
use agent_api_attachments::{code, message, AttachmentView, PutParams, PutResult, MAX_BYTES};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use use_case::{Handler, Message};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Keeps the bytes of one attachment under its id, or a fresh one.
pub struct PutAttachment(pub PutParams);

impl Message for PutAttachment {
    type Output = PutResult;
    type Error = Refusal;
}

pub struct PutAttachmentHandler {
    store: Arc<dyn BlobStore>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn Ids>,
}

impl PutAttachmentHandler {
    pub fn new(store: Arc<dyn BlobStore>, clock: Arc<dyn Clock>, ids: Arc<dyn Ids>) -> Self {
        Self { store, clock, ids }
    }
}

impl Handler<PutAttachment> for PutAttachmentHandler {
    async fn handle(&self, PutAttachment(p): PutAttachment) -> Result<PutResult, Refusal> {
        let bytes = STANDARD.decode(&p.data).map_err(|_| Refusal::new("INVALID_PARAMS", "data is not base64"))?;
        if bytes.is_empty() {
            return Err(Refusal::new("INVALID_PARAMS", "data is required"));
        }
        if bytes.len() as u64 > MAX_BYTES {
            return Err(Refusal::new(code::ATTACHMENT_TOO_LARGE, message::too_large(bytes.len() as u64, MAX_BYTES)));
        }
        let id = p.id.unwrap_or_else(|| self.ids.new_id());
        let view = AttachmentView { id: id.clone(), name: p.name, mime_type: p.mime_type, kind: p.kind, size_bytes: bytes.len() as u64, sha256: hex(&Sha256::digest(&bytes)), created_at_ms: self.clock.now_ms() };
        match self.store.put(&view, &bytes).map_err(Refusal::unavailable)? {
            Put::Created => Ok(PutResult { attachment: view }),
            // An attachment never changes: the same bytes again is the same attachment, other bytes under the id are refused.
            Put::Taken(held) if held.sha256 == view.sha256 => Ok(PutResult { attachment: held }),
            Put::Taken(_) => Err(Refusal::new(code::ATTACHMENT_EXISTS, message::exists(&id))),
        }
    }
}
