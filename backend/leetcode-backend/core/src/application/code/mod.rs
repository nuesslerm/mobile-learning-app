//! Running and formatting code on this server, with no LeetCode session.
use super::error::AppError;
use super::ports::CodeRunner;
use crate::domain::requests::{FormatRequest, RunRequest};
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct RunCode {
    pub request: RunRequest,
}

impl Message for RunCode {
    type Output = Value;
    type Error = AppError;
}

pub struct RunCodeHandler {
    pub runner: Arc<dyn CodeRunner>,
}

impl Handler<RunCode> for RunCodeHandler {
    async fn handle(&self, RunCode { request }: RunCode) -> Result<Value, AppError> {
        self.runner.run(&request).await.map_err(AppError::Upstream)
    }
}

pub struct FormatCode {
    pub request: FormatRequest,
}

impl Message for FormatCode {
    type Output = Value;
    type Error = AppError;
}

pub struct FormatCodeHandler {
    pub runner: Arc<dyn CodeRunner>,
}

impl Handler<FormatCode> for FormatCodeHandler {
    async fn handle(&self, FormatCode { request }: FormatCode) -> Result<Value, AppError> {
        self.runner.format(&request).await.map_err(AppError::Upstream)
    }
}
