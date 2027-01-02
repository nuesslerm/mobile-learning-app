//! The browser the human finishes a login in: one headed kiosk Chromium on a bare Xvfb screen, driven over CDP and never relaunched under them. There
//! is no display server, window manager or streamed desktop; the human watches JPEG frames of the page and sends taps and
//! keys back as CDP input (see `view`). Every operation is best-effort: a badly sized login is completable, no login at all
//! is not, so failures are logged and never block a session.
use super::descriptor::safe_url;
use super::log;
use super::screen::{Frame, Input, Screen, NO_BROWSER};
use cdp::attached::Attached;
use serde_json::Value;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

const DEFAULT_CDP_ENDPOINT: &str = "http://127.0.0.1:9222";
/// A real, current iOS Safari UA: login providers fingerprint it, and a string no device sends trips a bot check.
const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";
const BROWSER_START_TIMEOUT: Duration = Duration::from_secs(30);
const COOKIE_BANNER_DELAY: Duration = Duration::from_millis(800);
const COOKIE_BANNER_ATTEMPTS: u32 = 6;
/// The phone the login is presented on: the device preset's own viewport (iPhone 15 Pro).
const VIEWPORT: (i64, i64) = (393, 852);
const FRAME_QUALITY: u8 = 60;
const DISMISS_COOKIE_BANNER_JS: &str = include_str!("js/dismiss_cookie_banner.js");
const PREFILL_JS: &str = include_str!("js/prefill_login.js");
const EDITABLE_JS: &str = "(() => { const a = document.activeElement; return !!a && (a.isContentEditable || /^(INPUT|TEXTAREA)$/.test(a.tagName)); })()";

pub struct Config {
    pub user: String,
    pub cdp_endpoint: String,
}

impl Config {
    pub fn from_env() -> Config {
        Config {
            user: "abc".to_string(),
            cdp_endpoint: std::env::var("VNC_AUTH_CDP_ENDPOINT").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| DEFAULT_CDP_ENDPOINT.to_string()),
        }
    }
}

struct Desktop {
    config: Config,
    attached: Option<Attached>,
}

/// Three browser connections, each behind its own lock: navigation and cookie work hold theirs for seconds, and the viewer's
/// screenshots and the person's taps must wait for neither the navigation nor each other.
pub struct Launcher {
    inner: Mutex<Desktop>,
    view: Mutex<Option<Attached>>,
    input: Mutex<Option<Attached>>,
    cdp_endpoint: String,
    /// Kept outside `inner`: starting a login command must not wait for the navigation that holds that lock.
    user: String,
}

fn spawn_detached(mut command: Command, event: &str, fields: Vec<(&'static str, String)>) {
    use std::os::unix::process::CommandExt;
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    match waits::spawn(&mut command) {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => {
            let mut all = fields;
            all.push(("err", e.to_string()));
            log::error(event, &all);
        }
    }
}

/// Where a tool's login command writes its output (`VNC_AUTH_LOGIN_LOG_DIR`, default `/tmp`).
pub fn login_log_path(tool: &str) -> String {
    let dir = std::env::var("VNC_AUTH_LOGIN_LOG_DIR").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/tmp".to_string());
    format!("{}/vnc-auth-login-{}.log", dir.trim_end_matches('/'), file_safe(tool))
}

fn file_safe(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

impl Desktop {
    fn cdp_is_up(&self) -> bool {
        cdp::attached::browser_ws_url(&self.config.cdp_endpoint).is_ok()
    }

    /// Starts the browser at `url`: only the cold path, afterwards everything goes over CDP. `chromium` is the wrapper the
    /// image installs, which makes it a kiosk window with CDP on.
    fn spawn_browser(&self, url: &str) {
        let mut command = Command::new("s6-setuidgid");
        command.args([&self.config.user, "sh", "-c", "exec chromium \"$1\"", "exec", url]);
        spawn_detached(command, "vnc_auth.desktop_launcher.browser_spawn_failed", vec![("url", safe_url(url))]);
    }

    fn wait_for_cdp(&self) -> bool {
        waits::wait_until("the browser's CDP endpoint", BROWSER_START_TIMEOUT, || self.cdp_is_up().then_some(())).is_ok()
    }

    fn apply_mobile_emulation(page: &mut Attached) {
        match page.emulate_phone(MOBILE_USER_AGENT, VIEWPORT.0, VIEWPORT.1) {
            Ok(()) => log::info("vnc_auth.desktop_launcher.mobile_emulation_applied", &[("width", VIEWPORT.0.to_string()), ("height", VIEWPORT.1.to_string())]),
            Err(e) => log::error("vnc_auth.desktop_launcher.mobile_emulation_failed", &[("err", e)]),
        }
    }

    /// Attaches once and reuses; `None` when no browser is running to attach to.
    fn attached(&mut self) -> Result<Option<&mut Attached>, String> {
        if self.attached.is_none() {
            if !self.cdp_is_up() {
                return Ok(None);
            }
            let mut page = Attached::attach(&self.config.cdp_endpoint)?;
            Self::apply_mobile_emulation(&mut page);
            self.attached = Some(page);
        }
        Ok(self.attached.as_mut())
    }

    /// Drops a connection that went stale (the browser restarted under it).
    fn detach(&mut self) {
        self.attached = None;
    }

    /// Dismisses whatever consent banner the loaded page shows, in every frame (consent platforms often render inside an
    /// iframe), polling because a banner can render after the page's own load event.
    fn dismiss_cookie_banner(page: &mut Attached) {
        for attempt in 1..=COOKIE_BANNER_ATTEMPTS {
            waits::pace("the consent banner to render", COOKIE_BANNER_DELAY);
            let frames = match page.frames() {
                Ok(f) => f,
                Err(e) => {
                    log::error("vnc_auth.desktop_launcher.cookie_banner_check_failed", &[("attempt", attempt.to_string()), ("err", e)]);
                    return;
                }
            };
            let (mut dismissed, mut action, mut label) = (false, "none".to_string(), String::new());
            for frame in &frames {
                if let Ok(result) = page.eval_in_frame(&frame.id, DISMISS_COOKIE_BANNER_JS) {
                    if result["dismissed"] == Value::Bool(true) {
                        dismissed = true;
                        action = result["action"].as_str().unwrap_or("unknown").to_string();
                        label = result["label"].as_str().unwrap_or("").to_string();
                        break;
                    }
                }
            }
            log::info(
                "vnc_auth.desktop_launcher.cookie_banner_checked",
                &[("attempt", attempt.to_string()), ("frameCount", frames.len().to_string()), ("dismissed", dismissed.to_string()), ("action", action), ("label", label)],
            );
            if dismissed {
                return;
            }
        }
    }

    fn navigate_inner(&mut self, url: &str) -> Result<(), String> {
        if self.attached()?.is_none() {
            // Cold start: spawn AT the target so the human never sees a blank page that navigates a moment later.
            self.spawn_browser(url);
            if !self.wait_for_cdp() {
                log::error("vnc_auth.desktop_launcher.browser_never_came_up", &[("url", safe_url(url))]);
                return Ok(());
            }
            if self.attached()?.is_none() {
                return Ok(());
            }
        }
        let mut page = self.attached.take().ok_or("no browser attached")?;
        Self::apply_mobile_emulation(&mut page);
        let result = (|| {
            page.navigate(url)?;
            // A successful CDP call is not a successful navigation: assert against the document the browser ended up on.
            match page.eval("location.href") {
                Ok(landed) => {
                    let href = landed.as_str().unwrap_or("").to_string();
                    let wanted = url.split_once("://").map_or("", |(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(""));
                    if !href.is_empty() && !href.contains(wanted) {
                        log::error("vnc_auth.desktop_launcher.navigate_target_mismatch", &[("wantedHost", wanted.to_string()), ("landedUrl", safe_url(&href))]);
                    }
                }
                Err(e) => log::error("vnc_auth.desktop_launcher.navigate_verify_failed", &[("err", e)]),
            }
            log::info("vnc_auth.desktop_launcher.navigated", &[("url", safe_url(url))]);
            Self::dismiss_cookie_banner(&mut page);
            Ok::<(), String>(())
        })();
        if result.is_ok() {
            self.attached = Some(page);
        }
        result
    }
}

impl Launcher {
    pub fn new(config: Config) -> Launcher {
        let (cdp_endpoint, user) = (config.cdp_endpoint.clone(), config.user.clone());
        Launcher { inner: Mutex::new(Desktop { config, attached: None }), view: Mutex::new(None), input: Mutex::new(None), cdp_endpoint, user }
    }

    /// The user the login commands run as: what checks of a login must run as too.
    pub fn user(&self) -> &str {
        &self.user
    }

    fn desktop(&self) -> std::sync::MutexGuard<'_, Desktop> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs the tool's login command in the background, its output kept in a log file. It finds the browser through
    /// `$BROWSER`; no display is needed, only a name for the tools that refuse to open a browser without one.
    pub fn run_login(&self, tool: &str, command: &str) {
        // Fresh and owner-only before the command starts: the log may hold the token the command prints (`outputSecret`).
        let log = login_log_path(tool);
        let script = format!("rm -f {log}; (umask 077; : > {log}); {command} >{log} 2>&1");
        let mut login = Command::new("s6-setuidgid");
        login.args([&self.user, "bash", "-lc", &script]).env("BROWSER", "chromium").env("DISPLAY", ":99");
        spawn_detached(login, "vnc_auth.desktop_launcher.spawn_failed", vec![("tool", tool.to_string())]);
    }

    pub fn navigate(&self, url: &str) {
        let mut desktop = self.desktop();
        if let Err(e) = desktop.navigate_inner(url) {
            desktop.detach();
            // A navigation error quotes the whole URL, which may carry a magic-link token.
            log::error("vnc_auth.desktop_launcher.navigate_failed", &[("url", safe_url(url)), ("err", e.replace(url, &safe_url(url)))]);
        }
    }

    /// Fills the login email field (the page's own email/username input), conservatively: nothing is touched otherwise.
    pub fn prefill_login(&self, email: &str) {
        let mut desktop = self.desktop();
        let outcome = desktop.attached().and_then(|page| match page {
            Some(page) => page.eval(&PREFILL_JS.replace("EMAIL_PLACEHOLDER", &Value::String(email.to_string()).to_string())).map(Some),
            None => Ok(None),
        });
        match outcome {
            Ok(Some(result)) => log::info("vnc_auth.desktop_launcher.prefilled", &[("result", result.to_string())]),
            Ok(None) => {}
            Err(e) => log::error("vnc_auth.desktop_launcher.prefill_failed", &[("err", e)]),
        }
    }

    /// One of the viewer's own connections, attached on first use and dropped when it fails (the browser restarted under it).
    fn with_connection<T>(&self, slot: &Mutex<Option<Attached>>, operation: impl FnOnce(&mut Attached) -> Result<T, String>) -> Result<T, String> {
        let mut connection = slot.lock().unwrap_or_else(|e| e.into_inner());
        if connection.is_none() {
            if cdp::attached::browser_ws_url(&self.cdp_endpoint).is_err() {
                return Err(NO_BROWSER.to_string());
            }
            *connection = Some(Attached::attach(&self.cdp_endpoint)?);
        }
        let outcome = operation(connection.as_mut().ok_or(NO_BROWSER)?);
        if outcome.is_err() {
            *connection = None;
        }
        outcome
    }

    /// The address of the page the viewer shows.
    pub fn address(&self) -> Result<String, String> {
        self.with_connection(&self.view, |page| page.location().map(|(url, _)| url))
    }

    /// Clears the login browser's cookies and cache, so the next sign-in starts from the account chooser. `false` when no
    /// browser is running (nothing to clear) or it could not be done.
    pub fn clear_browser(&self) -> bool {
        self.with_connection(&self.input, |page| page.clear_browser_data()).is_ok()
    }

    /// The `(name, value)` of every cookie the browser would send to `urls`; empty when there is no browser.
    pub fn cookies(&self, urls: &[String]) -> Vec<(String, String)> {
        let mut desktop = self.desktop();
        let found = desktop.attached().and_then(|page| match page {
            Some(page) => page.cookies(Some(urls)).map(Some),
            None => Ok(None),
        });
        match found {
            // Never log values: a session cookie is a bearer credential.
            Ok(Some(all)) => {
                log::info("vnc_auth.desktop_launcher.cookies_read", &[("count", all.len().to_string())]);
                all.iter().filter_map(|c| Some((c["name"].as_str()?.to_string(), c["value"].as_str()?.to_string()))).collect()
            }
            Ok(None) => Vec::new(),
            Err(e) => {
                log::error("vnc_auth.desktop_launcher.cookies_failed", &[("err", e)]);
                Vec::new()
            }
        }
    }
}

impl Screen for Launcher {
    fn frame(&self) -> Result<Frame, String> {
        self.with_connection(&self.view, |page| {
            let jpeg = page.screenshot_jpeg(FRAME_QUALITY)?;
            let editable = page.eval(EDITABLE_JS).ok().and_then(|v| v.as_bool()).unwrap_or(false);
            Ok(Frame { jpeg, editable })
        })
    }

    fn input(&self, input: &Input) -> Result<(), String> {
        self.with_connection(&self.input, |page| match input {
            Input::Tap { x, y } => page.click(*x, *y),
            Input::Scroll { x, y, dy } => page.wheel(*x, *y, *dy),
            Input::Text(text) => page.insert_text(text),
            Input::Key(key) => page.press_key(key),
        })
    }
}
