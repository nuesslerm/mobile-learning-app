use crate::application::error::AppError;
use crate::application::ports::{CaptureTool, Clock, Leetcode, Ports, SessionStore};
use crate::domain::login_window::LoginWindow;
use crate::domain::session::Session;
use serde_json::json;
use std::sync::{Arc, Mutex, PoisonError};

/// A stored session is re-verified with LeetCode when it was last verified longer ago than this.
const REFRESH_INTERVAL_MS: f64 = 60.0 * 60.0 * 1000.0;

/// The session a relay to LeetCode goes out under.
pub(in crate::application) struct CurrentSession {
    store: Arc<dyn SessionStore>,
    leetcode: Arc<dyn Leetcode>,
    capture: Arc<dyn CaptureTool>,
    clock: Arc<dyn Clock>,
    login: Arc<Mutex<LoginWindow>>,
}

impl CurrentSession {
    pub(in crate::application) fn new(ports: &Ports, login: Arc<Mutex<LoginWindow>>) -> Self {
        let Ports { store, leetcode, capture, clock, .. } = ports.clone();
        Self { store, leetcode, capture, clock, login }
    }

    /// The stored session, re-verified when it is over an hour old; without one, the capture tool is asked to start a login.
    pub(super) async fn find(&self) -> Result<Option<Session>, AppError> {
        let now = self.clock.now_ms();
        let mut session = self.store.get().await.map_err(AppError::Store)?;
        if let Some(current) = &session {
            if current.last_verified_at().is_some_and(|at| now as f64 - at > REFRESH_INTERVAL_MS) {
                session = self.refresh(now).await.map_err(AppError::Upstream)?;
            }
        }
        if session.is_none() {
            self.ask_for_login(now);
        }
        Ok(session)
    }

    pub(in crate::application) async fn required(&self) -> Result<Session, AppError> {
        self.find().await?.ok_or(AppError::NoSession)
    }

    async fn refresh(&self, now: u64) -> Result<Option<Session>, String> {
        let Some(current) = self.store.get().await? else { return Ok(None) };
        let status = self.leetcode.user_status(&current).await?;
        if status["isSignedIn"] != json!(true) {
            self.store.mark_expired().await?;
            return Ok(None);
        }
        let refreshed = current.verified(now);
        self.store.set(&refreshed).await?;
        Ok(Some(refreshed))
    }

    /// Only a peek at the window: the capture tool opens it itself, through `StartLoginCapture`.
    fn ask_for_login(&self, now: u64) {
        let active = self.login.lock().unwrap_or_else(PoisonError::into_inner).active_until(now);
        if active.is_none() {
            self.capture.request_login();
        }
    }
}
