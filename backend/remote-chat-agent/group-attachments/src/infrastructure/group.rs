use crate::application::delete_attachment::{DeleteAttachment, DeleteAttachmentHandler};
use crate::application::ports::{BlobStore, Clock, Ids, Refusal};
use crate::application::put_attachment::{PutAttachment, PutAttachmentHandler};
use crate::application::read_attachment::{ReadAttachment, ReadAttachmentHandler};
use crate::application::stage_attachments::{StageAttachments, StageAttachmentsHandler};
use agent_api_attachments::{self as api, GetParams, IdParams, PutParams, StageParams};
use agent_api_proto::{code, GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 4] = [Served::service(api::UPLOAD_PUT, &[]), Served::service(api::GET, &[]), Served::service(api::DELETE, &[]), Served::service(api::STAGE, &[exec_fs::PUT_BLOB, exec_fs::PUT_TEMP])];

/// The use cases of the group, bound to what they stand on.
pub struct Attachments {
    pub put: UseCase<PutAttachment>,
    pub read: UseCase<ReadAttachment>,
    pub delete: UseCase<DeleteAttachment>,
    pub stage: UseCase<StageAttachments>,
}

impl Attachments {
    pub fn new(store: Arc<dyn BlobStore>, clock: Arc<dyn Clock>, ids: Arc<dyn Ids>, executors: Arc<dyn Executors>) -> Arc<Attachments> {
        Arc::new(Attachments {
            put: UseCase::bind(PutAttachmentHandler::new(store.clone(), clock, ids)),
            read: UseCase::bind(ReadAttachmentHandler::new(store.clone())),
            delete: UseCase::bind(DeleteAttachmentHandler::new(store.clone())),
            stage: UseCase::bind(StageAttachmentsHandler::new(store, executors)),
        })
    }
}

pub struct AttachmentsGroup {
    attachments: Arc<Attachments>,
}

impl AttachmentsGroup {
    pub fn new(attachments: Arc<Attachments>) -> AttachmentsGroup {
        AttachmentsGroup { attachments }
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Refusal> {
        let params = call.params;
        match call.method.name() {
            "upload.put" => value(self.attachments.put.run(PutAttachment(PutParams::parse(params).map_err(invalid)?)).await),
            "attachment.get" => value(self.attachments.read.run(ReadAttachment(GetParams::parse(params).map_err(invalid)?)).await),
            "attachment.delete" => value(self.attachments.delete.run(DeleteAttachment(IdParams::parse(params).map_err(invalid)?)).await),
            "attachment.stage" => value(self.attachments.stage.run(StageAttachments(StageParams::parse(params).map_err(invalid)?)).await),
            other => unreachable!("{other} is no method of attachments (SERVED)"),
        }
    }
}

fn invalid(e: agent_api_proto::ParamError) -> Refusal {
    Refusal::new(code::INVALID_PARAMS, e.0)
}

fn value<T: Serialize>(result: Result<T, Refusal>) -> Result<Value, Refusal> {
    result.map(|r| serde_json::to_value(r).expect("a result serializes"))
}

#[async_trait]
impl Group for AttachmentsGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        match self.answer(&call).await {
            Ok(result) => Response::result(call.id, result),
            Err(Refusal { code, message }) => Response::error(call.id, &code, message),
        }
    }
}
