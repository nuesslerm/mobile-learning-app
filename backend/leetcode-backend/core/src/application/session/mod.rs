//! The LeetCode session the relays need: who is signed in, and storing a new one.
mod current;

pub(super) use current::CurrentSession;

use super::error::AppError;
use super::ports::{Clock, Leetcode, Ports, SessionStore};
use crate::domain::login_window::LoginWindow;
use crate::domain::requests::NonEmpty;
use crate::domain::session::{parse_cookie, Session};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use use_case::{Handler, Message};

/// Who LeetCode says is signed in; nobody when there is no session.
pub struct CheckSession;

impl Message for CheckSession {
    type Output = Value;
    type Error = AppError;
}

pub struct CheckSessionHandler {
    session: CurrentSession,
    leetcode: Arc<dyn Leetcode>,
}

impl CheckSessionHandler {
    pub fn new(ports: &Ports, login: Arc<Mutex<LoginWindow>>) -> Self {
        Self { session: CurrentSession::new(ports, login), leetcode: ports.leetcode.clone() }
    }
}

impl Handler<CheckSession> for CheckSessionHandler {
    async fn handle(&self, _: CheckSession) -> Result<Value, AppError> {
        match self.session.find().await? {
            None => Ok(json!({ "isSignedIn": false, "username": null })),
            Some(session) => self.leetcode.user_status(&session).await.map_err(AppError::Upstream),
        }
    }
}

/// Stores the session of a `document.cookie` string.
#[derive(Debug, Clone, Deserialize)]
pub struct SaveSession {
    pub cookie: NonEmpty,
}

impl Message for SaveSession {
    type Output = ();
    type Error = AppError;
}

pub struct SaveSessionHandler {
    pub store: Arc<dyn SessionStore>,
    pub clock: Arc<dyn Clock>,
}

impl Handler<SaveSession> for SaveSessionHandler {
    async fn handle(&self, SaveSession { cookie }: SaveSession) -> Result<(), AppError> {
        let parsed = parse_cookie(cookie.as_str());
        let Some(session_id) = parsed.session_id else {
            return Err(AppError::InvalidCookie("Cookie string has no LEETCODE_SESSION value".to_string()));
        };
        let session = Session::new(&session_id, parsed.csrf_token.as_deref().unwrap_or(""), self.clock.now_ms());
        self.store.set(&session).await.map_err(AppError::Store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{EchoRunner, FakeCapture, FakeLeetcode, FixedClock, MemorySessions};
    use use_case::UseCase;

    const HOUR: u64 = 60 * 60 * 1000;

    struct World {
        sessions: Arc<MemorySessions>,
        leetcode: Arc<FakeLeetcode>,
        capture: Arc<FakeCapture>,
        login: Arc<Mutex<LoginWindow>>,
        ports: Ports,
    }

    /// Two hours in, with a session verified at `verified_at`.
    fn world(verified_at: Option<u64>) -> World {
        let (sessions, leetcode, capture) = (MemorySessions::holding(verified_at.map(|at| Session::new("sid", "csrf", at))), FakeLeetcode::signed_in(), FakeCapture::new());
        let ports = Ports { store: sessions.clone(), leetcode: leetcode.clone(), capture: capture.clone(), runner: Arc::new(EchoRunner), clock: FixedClock::at(2 * HOUR) };
        World { sessions, leetcode, capture, login: Arc::default(), ports }
    }

    async fn check(world: &World) -> Result<Value, AppError> {
        UseCase::bind(CheckSessionHandler::new(&world.ports, world.login.clone())).run(CheckSession).await
    }

    #[tokio::test]
    async fn given_no_session_when_it_is_checked_then_a_login_is_asked_for_unless_one_is_already_running() {
        // Given no stored session
        let world = world(None);
        // When it is checked before and while a capture runs
        let before = check(&world).await;
        world.login.lock().unwrap().start(2 * HOUR);
        let during = check(&world).await;
        // Then nobody is signed in and only the first check asked for a login
        assert_eq!((before, during), (Ok(json!({ "isSignedIn": false, "username": null })), Ok(json!({ "isSignedIn": false, "username": null }))));
        assert_eq!(world.capture.asked(), 1);
    }

    #[tokio::test]
    async fn given_a_session_verified_over_an_hour_ago_when_it_is_checked_then_it_is_verified_again_and_dropped_once_leetcode_refuses_it() {
        // Given an old session LeetCode still takes, and one it does not
        let (taken, refused) = (world(Some(0)), world(Some(0)));
        refused.leetcode.answer_status(Ok(json!({ "isSignedIn": false })));
        // When each is checked
        let answers = (check(&taken).await, check(&refused).await);
        // Then the first is stored as just verified, and the second is expired and a login is asked for
        assert_eq!(answers, (Ok(json!({ "isSignedIn": true, "username": "ada" })), Ok(json!({ "isSignedIn": false, "username": null }))));
        assert_eq!(taken.sessions.stored().unwrap().last_verified_at(), Some(2.0 * HOUR as f64));
        assert_eq!((refused.sessions.stored().unwrap().to_value()["status"].clone(), refused.capture.asked()), (json!("expired"), 1));
    }

    #[tokio::test]
    async fn given_a_cookie_string_without_a_session_when_it_is_saved_then_it_is_refused_and_nothing_is_stored() {
        let world = world(None);
        let save = UseCase::bind(SaveSessionHandler { store: world.ports.store.clone(), clock: world.ports.clock.clone() });
        let cookie = NonEmpty::try_from("csrftoken=c".to_string()).unwrap();
        assert!(matches!(save.run(SaveSession { cookie }).await, Err(AppError::InvalidCookie(_))));
        assert_eq!(world.sessions.stored(), None);
    }
}
