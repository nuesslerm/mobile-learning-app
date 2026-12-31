//! The one login capture that may run at a time.
use super::ports::Clock;
use crate::domain::login_window::{CaptureStart, LoginWindow};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, PoisonError};
use use_case::{Handler, Message};

/// When the running capture ends, if one runs.
pub struct ShowLoginCapture;

impl Message for ShowLoginCapture {
    type Output = Option<u64>;
    type Error = Infallible;
}

pub struct ShowLoginCaptureHandler {
    pub login: Arc<Mutex<LoginWindow>>,
    pub clock: Arc<dyn Clock>,
}

impl Handler<ShowLoginCapture> for ShowLoginCaptureHandler {
    async fn handle(&self, _: ShowLoginCapture) -> Result<Option<u64>, Infallible> {
        Ok(self.login.lock().unwrap_or_else(PoisonError::into_inner).active_until(self.clock.now_ms()))
    }
}

/// The capture tool registers an attempt before it opens a browser.
pub struct StartLoginCapture;

impl Message for StartLoginCapture {
    type Output = CaptureStart;
    type Error = Infallible;
}

pub struct StartLoginCaptureHandler {
    pub login: Arc<Mutex<LoginWindow>>,
    pub clock: Arc<dyn Clock>,
}

impl Handler<StartLoginCapture> for StartLoginCaptureHandler {
    async fn handle(&self, _: StartLoginCapture) -> Result<CaptureStart, Infallible> {
        Ok(self.login.lock().unwrap_or_else(PoisonError::into_inner).start(self.clock.now_ms()))
    }
}
