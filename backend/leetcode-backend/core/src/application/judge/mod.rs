//! The relays to leetcode.com's judge, each under the stored session.
use super::error::AppError;
use super::ports::{Leetcode, Ports};
use super::session::CurrentSession;
use crate::domain::login_window::LoginWindow;
use crate::domain::requests::{SubmitRequest, TestRequest};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use use_case::{Handler, Message};

/// Runs code against inputs of the caller's choice.
pub struct TestSolution {
    pub request: TestRequest,
}

impl Message for TestSolution {
    type Output = Value;
    type Error = AppError;
}

pub struct TestSolutionHandler {
    session: CurrentSession,
    leetcode: Arc<dyn Leetcode>,
}

impl TestSolutionHandler {
    pub fn new(ports: &Ports, login: Arc<Mutex<LoginWindow>>) -> Self {
        Self { session: CurrentSession::new(ports, login), leetcode: ports.leetcode.clone() }
    }
}

impl Handler<TestSolution> for TestSolutionHandler {
    async fn handle(&self, TestSolution { request }: TestSolution) -> Result<Value, AppError> {
        let session = self.session.required().await?;
        self.leetcode.test(&session, &request).await.map_err(AppError::Upstream)
    }
}

/// Hands code in to be judged.
pub struct SubmitSolution {
    pub request: SubmitRequest,
}

impl Message for SubmitSolution {
    type Output = Value;
    type Error = AppError;
}

pub struct SubmitSolutionHandler {
    session: CurrentSession,
    leetcode: Arc<dyn Leetcode>,
}

impl SubmitSolutionHandler {
    pub fn new(ports: &Ports, login: Arc<Mutex<LoginWindow>>) -> Self {
        Self { session: CurrentSession::new(ports, login), leetcode: ports.leetcode.clone() }
    }
}

impl Handler<SubmitSolution> for SubmitSolutionHandler {
    async fn handle(&self, SubmitSolution { request }: SubmitSolution) -> Result<Value, AppError> {
        let session = self.session.required().await?;
        self.leetcode.submit(&session, &request).await.map_err(AppError::Upstream)
    }
}

/// How far a test or a submission has come.
pub struct PollResult {
    pub id: String,
}

impl Message for PollResult {
    type Output = Value;
    type Error = AppError;
}

pub struct PollResultHandler {
    session: CurrentSession,
    leetcode: Arc<dyn Leetcode>,
}

impl PollResultHandler {
    pub fn new(ports: &Ports, login: Arc<Mutex<LoginWindow>>) -> Self {
        Self { session: CurrentSession::new(ports, login), leetcode: ports.leetcode.clone() }
    }
}

impl Handler<PollResult> for PollResultHandler {
    async fn handle(&self, PollResult { id }: PollResult) -> Result<Value, AppError> {
        let session = self.session.required().await?;
        self.leetcode.poll(&session, &id).await.map_err(AppError::Upstream)
    }
}
