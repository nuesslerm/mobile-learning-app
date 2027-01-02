use super::ports::{BlobStore, Refusal};
use agent_api_attachments::{code, message, staged_path, StageParams, StageResult, StagedFile, STAGE_IGNORE_CONTENT, STAGE_IGNORE_PATH};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use exec_proto::Code;
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Writes each attachment into the workspace at its staged path. All ids are looked up before anything is written, so an unknown one
/// writes nothing; a file already in place (an earlier stage of the same attachment) is the same file, because an attachment never changes.
pub struct StageAttachments(pub StageParams);

impl Message for StageAttachments {
    type Output = StageResult;
    type Error = Refusal;
}

pub struct StageAttachmentsHandler {
    store: Arc<dyn BlobStore>,
    executors: Arc<dyn Executors>,
}

impl StageAttachmentsHandler {
    pub fn new(store: Arc<dyn BlobStore>, executors: Arc<dyn Executors>) -> Self {
        Self { store, executors }
    }
}

impl Handler<StageAttachments> for StageAttachmentsHandler {
    async fn handle(&self, StageAttachments(p): StageAttachments) -> Result<StageResult, Refusal> {
        let channel = self.executors.get(&p.workspace).ok_or_else(|| Refusal::new(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {}", p.workspace)))?;
        let place = self.executors.place(&p.workspace);
        let mut found = Vec::new();
        for id in &p.ids {
            let (view, bytes) = self.store.read(id, 0, u64::MAX).map_err(Refusal::unavailable)?.ok_or_else(|| Refusal::new(code::ATTACHMENT_NOT_FOUND, message::not_found(id)))?;
            found.push((view, bytes));
        }
        let mut files = Vec::new();
        if p.temp {
            for (view, bytes) in found {
                let wrote = channel.call(exec_fs::PUT_TEMP, serde_json::json!({"name": view.name, "data": STANDARD.encode(&bytes)})).await.map_err(|e| Refusal::new(e.code(), e.message()))?;
                let path = wrote.result["path"].as_str().unwrap_or_default().to_string();
                files.push(StagedFile { id: view.id, name: view.name, path, size_bytes: view.size_bytes });
            }
            return Ok(StageResult { files });
        }
        let put = |path: String, bytes: Vec<u8>| {
            let channel = channel.clone();
            let place = place.clone();
            async move {
                let at = place.path(&path).map_err(|e| Refusal::new(Code::InvalidArgs.as_str(), e))?;
                match channel.call(exec_fs::PUT_BLOB, serde_json::json!({"path": at, "data": STANDARD.encode(&bytes)})).await {
                    Ok(_) => Ok(()),
                    Err(rca_exec_channel::remote::RemoteError::Action { code, .. }) if code == Code::AlreadyExists.as_str() => Ok(()),
                    Err(e) => Err(Refusal::new(e.code(), e.message())),
                }
            }
        };
        put(STAGE_IGNORE_PATH.to_string(), STAGE_IGNORE_CONTENT.as_bytes().to_vec()).await?;
        for (view, bytes) in found {
            let path = staged_path(&view.id, &view.name);
            put(path.clone(), bytes).await?;
            files.push(StagedFile { id: view.id, name: view.name, path, size_bytes: view.size_bytes });
        }
        Ok(StageResult { files })
    }
}
