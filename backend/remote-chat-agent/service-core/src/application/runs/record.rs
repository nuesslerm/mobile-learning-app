//! The file the app's runs list reads (`domain::run_rows`), beside the run log of runs that name no checkout.
use crate::domain::run_rows::{self, Finished, Started};
use crate::domain::settings::Settings;
use remote_chat_agent_core::application::ports::WorkspaceFiles;
use serde_json::Value;
use std::path::PathBuf;
use super::default_run_log;

pub(super) struct Record<'a> {
    fs: &'a dyn WorkspaceFiles,
    path: PathBuf,
}

impl<'a> Record<'a> {
    pub(super) fn new(fs: &'a dyn WorkspaceFiles, settings: &Settings) -> Self {
        Self { fs, path: default_run_log(settings).with_file_name("dispatch-runs.jsonl") }
    }

    pub(super) fn rows(&self) -> Vec<Value> {
        self.fs.read(&self.path).map_or_else(Vec::new, |bytes| run_rows::rows_of(&String::from_utf8_lossy(&bytes)))
    }

    pub(super) fn started(&self, run: &Started<'_>) {
        self.append(run_rows::started(run));
    }

    pub(super) fn finished(&self, run: &Finished<'_>) {
        self.append(run_rows::finished(run));
        if let Some(kept) = run_rows::pruned(self.rows()) {
            let _ = self.fs.write(&self.path, run_rows::text_of(&kept).as_bytes());
        }
    }

    fn append(&self, row: Value) {
        let _ = self.fs.append(&self.path, run_rows::text_of(&[row]).as_bytes());
    }
}
