use crate::application::ports::{BrowserSession, LaunchOptions, PortError, Ports};
use crate::domain::config::{CaptureConfig, Mode};
use crate::domain::cookies::session_cookie_header;
use crate::domain::outcome::Outcome;
use use_case::{Handler, Message};

/// One capture attempt: register with the backend, stand up the display (remote only), open the browser, tell the person where to
/// sign in, wait for the sign-in, take the cookies, push them and tell the person, then tear everything down.
pub struct CaptureCookie;

/// The error is only for an attempt that could not begin (the backend or the display refused); every later branch is an `Outcome`.
impl Message for CaptureCookie {
    type Output = Outcome;
    type Error = PortError;
}

pub struct CaptureCookieHandler {
    config: CaptureConfig,
    ports: Ports,
}

enum Waited {
    SignedIn,
    TimedOut,
}

impl Handler<CaptureCookie> for CaptureCookieHandler {
    async fn handle(&self, _: CaptureCookie) -> Result<Outcome, PortError> {
        let registration = self.ports.backend.register().await?;
        if !registration.started {
            return Ok(Outcome::AlreadyActive { expires_at: registration.expires_at });
        }

        let display = match self.config.mode {
            Mode::Remote => Some(self.ports.displays.start(self.config.novnc_port).await?),
            Mode::Local => None,
        };
        let mut session: Option<Box<dyn BrowserSession>> = None;

        let outcome = match self.attempt(display.as_deref().map(|d| d.display().to_string()), &mut session).await {
            Ok(outcome) => outcome,
            Err(error) => {
                let message = error.0;
                self.tell(&format!("LeetCode login-capture failed: {message}")).await;
                Outcome::Failed { message }
            }
        };

        if let Some(session) = &session {
            session.close().await;
        }
        if let Some(display) = &display {
            display.teardown().await;
        }
        Ok(outcome)
    }
}

impl CaptureCookieHandler {
    pub fn new(config: CaptureConfig, ports: Ports) -> Self {
        Self { config, ports }
    }

    async fn attempt(&self, display: Option<String>, session_slot: &mut Option<Box<dyn BrowserSession>>) -> Result<Outcome, PortError> {
        let session = self.ports.browsers.launch(&LaunchOptions { display }, &self.config.login_url).await?;
        let session = session_slot.insert(session);

        let login_target = match self.config.mode {
            Mode::Remote => format!("http://leetcode-capture:{}/vnc.html", self.config.novnc_port),
            Mode::Local => "this machine directly (a Chromium window has opened)".to_string(),
        };
        self.tell(&format!("LeetCode session expired — log in now: {login_target}")).await;

        if let Waited::TimedOut = self.wait_for_sign_in(session.as_ref()).await? {
            self.tell("LeetCode login-capture timed out waiting for sign-in.").await;
            return Ok(Outcome::TimedOut);
        }

        let cookies = session.cookies().await?;
        let Some(cookie) = session_cookie_header(&cookies) else {
            self.tell("LeetCode sign-in detected but session cookies were not found.").await;
            return Ok(Outcome::NoCookiesFound);
        };

        self.ports.backend.submit_cookie(&cookie).await?;
        self.tell("LeetCode session captured and pushed to the backend successfully.").await;
        Ok(Outcome::Succeeded)
    }

    /// Polls every `poll_interval` until the person is signed in, giving up once `capture_timeout` has passed (the backend's own
    /// capture registry expires on the same five minutes).
    async fn wait_for_sign_in(&self, session: &dyn BrowserSession) -> Result<Waited, PortError> {
        let timeout_ms = u64::try_from(self.config.capture_timeout.as_millis()).unwrap_or(u64::MAX);
        let interval_ms = u64::try_from(self.config.poll_interval.as_millis()).unwrap_or(u64::MAX);
        let deadline = self.ports.clock.now_ms().saturating_add(timeout_ms);
        loop {
            if session.check_signed_in().await? {
                return Ok(Waited::SignedIn);
            }
            if self.ports.clock.now_ms() >= deadline {
                return Ok(Waited::TimedOut);
            }
            self.ports.clock.sleep_ms(interval_ms).await;
        }
    }

    /// A failed notification must never mask the real outcome.
    async fn tell(&self, text: &str) {
        let _ = self.ports.notifier.notify(text).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cookies::Cookie;
    use crate::testing::{Events, FakeBackend, FakeBrowser, FakeClock, FakeDisplays, FakeNotifier};
    use std::sync::Arc;
    use std::time::Duration;
    use use_case::UseCase;

    fn config(mode: Mode) -> CaptureConfig {
        CaptureConfig {
            mode,
            novnc_port: 6080,
            capture_timeout: Duration::from_secs(10),
            poll_interval: Duration::from_secs(5),
            login_url: "https://leetcode.test/login".into(),
        }
    }

    fn signed_in_cookies() -> Vec<Cookie> {
        vec![Cookie { name: "LEETCODE_SESSION".into(), value: "s".into() }, Cookie { name: "csrftoken".into(), value: "c".into() }]
    }

    fn ports(events: &Events, started: bool, browser: Arc<FakeBrowser>) -> Ports {
        Ports {
            backend: Arc::new(FakeBackend::new(events, started)),
            notifier: Arc::new(FakeNotifier { events: events.clone(), fail: false }),
            browsers: Arc::new(browser),
            displays: Arc::new(FakeDisplays { events: events.clone() }),
            clock: Arc::new(FakeClock::default()),
        }
    }

    async fn attempt(mode: Mode, ports: Ports) -> Outcome {
        UseCase::bind(CaptureCookieHandler::new(config(mode), ports)).run(CaptureCookie).await.unwrap()
    }

    fn position(events: &[String], prefix: &str) -> usize {
        events.iter().position(|e| e.starts_with(prefix)).unwrap_or_else(|| panic!("no {prefix} in {events:?}"))
    }

    #[tokio::test]
    async fn given_a_capture_already_active_when_run_then_no_browser_opens_and_the_expiry_is_reported() {
        let events = Events::default();
        let browser = FakeBrowser::new(&events, vec![true], signed_in_cookies());

        let outcome = attempt(Mode::Local, ports(&events, false, browser)).await;

        assert_eq!(outcome, Outcome::AlreadyActive { expires_at: 777 });
        assert_eq!(events.all(), ["backend.register"]);
    }

    #[tokio::test]
    async fn given_a_person_who_signs_in_when_run_remotely_then_the_cookie_is_pushed_and_the_display_comes_down_after_the_browser() {
        let events = Events::default();
        let browser = FakeBrowser::new(&events, vec![false, true], signed_in_cookies());

        let outcome = attempt(Mode::Remote, ports(&events, true, browser)).await;

        let log = events.all();
        assert_eq!(outcome, Outcome::Succeeded);
        assert!(log.contains(&"backend.submit LEETCODE_SESSION=s; csrftoken=c".to_string()));
        assert!(position(&log, "backend.register") < position(&log, "display.start 6080"));
        assert!(position(&log, "browser.close") < position(&log, "display.teardown"));
    }

    #[tokio::test]
    async fn given_no_sign_in_before_the_deadline_when_run_then_it_times_out_without_submitting() {
        let events = Events::default();
        let browser = FakeBrowser::new(&events, vec![false], signed_in_cookies());

        let outcome = attempt(Mode::Local, ports(&events, true, browser)).await;

        assert_eq!(outcome, Outcome::TimedOut);
        assert!(!events.all().iter().any(|e| e.starts_with("backend.submit")));
        assert!(events.all().iter().any(|e| e.contains("timed out")));
    }

    #[tokio::test]
    async fn given_a_sign_in_without_the_session_cookies_when_run_then_no_cookies_are_found_and_nothing_is_pushed() {
        let events = Events::default();
        let browser = FakeBrowser::new(&events, vec![true], vec![]);

        let outcome = attempt(Mode::Local, ports(&events, true, browser)).await;

        assert_eq!(outcome, Outcome::NoCookiesFound);
        assert!(!events.all().iter().any(|e| e.starts_with("backend.submit")));
    }

    #[tokio::test]
    async fn given_a_browser_that_cannot_launch_when_run_then_the_failure_is_the_outcome_and_the_display_is_still_torn_down() {
        let events = Events::default();
        let browser = FakeBrowser::failing_to_launch(&events, "no chromium");

        let outcome = attempt(Mode::Remote, ports(&events, true, browser)).await;

        assert_eq!(outcome, Outcome::Failed { message: "no chromium".into() });
        assert!(events.all().contains(&"display.teardown".to_string()));
    }
}
