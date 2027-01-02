//! Voice edits: the planner the routes ask for alternatives, and the writer of the edit-latency record.
use crate::application::edits::plan_edits::{PlanEdits, PlanEditsHandler, PlanError, Planned};
use crate::application::edits::record_edit::{RecordEdit, RecordEditHandler};
use crate::application::ports::opencode_client::Client;
use remote_chat_agent_core::application::ports::WorkspaceFiles;
use serde_json::{Map, Value};
use super::ask::Ask;
use use_case::{blocking, UseCase};

pub struct Planner(UseCase<PlanEdits>);

impl Planner {
    pub fn new(client: Client, ask: &Ask) -> Self {
        Self(UseCase::bind(PlanEditsHandler::new(client, ask.use_case())))
    }

    pub async fn plan(&self, transcript: &str, code: &str, language: &str) -> Result<Planned, PlanError> {
        self.0.run(PlanEdits { transcript: transcript.into(), code: code.into(), language: language.into() }).await
    }
}

/// The kernel's host name, `unknown` when it cannot be read.
fn host_name(files: &dyn WorkspaceFiles) -> String {
    files.read(std::path::Path::new("/proc/sys/kernel/hostname")).and_then(|b| String::from_utf8(b).ok()).map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).unwrap_or_else(|| "unknown".into())
}

pub struct EditStats {
    pub host: String,
}

impl EditStats {
    pub fn new(files: &dyn WorkspaceFiles) -> Self {
        Self { host: host_name(files) }
    }

    pub fn record(&self, row: Map<String, Value>) {
        let Ok(()) = blocking::UseCase::bind(RecordEditHandler::new(&self.host)).run(RecordEdit { row });
    }
}
