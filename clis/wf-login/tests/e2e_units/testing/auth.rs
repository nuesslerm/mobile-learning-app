//! `wf secret login listener` driving a real desktop Chromium through a whole login. Integration tier: the flow tests (`flow/auth.rs`) double the browser.
use serde_json::{json, Value};
use std::net::TcpListener;
use std::time::Duration;
use crate::rig::*;
use crate::support::{spawn_wf, RunOpts};

const SIGNED_IN: &str = "Signed in. You can close this page.";

fn chrome() -> Option<String> {
    cdp::launch::find_chromium().map(|p| p.display().to_string())
}

/// `(width, height)` from a JPEG's first start-of-frame marker.
fn jpeg_size(bytes: &[u8]) -> (u32, u32) {
    let mut at = 2;
    while at + 9 < bytes.len() {
        let (marker, len) = (bytes[at + 1], u32::from(bytes[at + 2]) << 8 | u32::from(bytes[at + 3]));
        if bytes[at] == 0xFF && (0xC0..=0xC2).contains(&marker) {
            return (u32::from(bytes[at + 7]) << 8 | u32::from(bytes[at + 8]), u32::from(bytes[at + 5]) << 8 | u32::from(bytes[at + 6]));
        }
        at += 2 + len as usize;
    }
    panic!("no start-of-frame marker");
}

#[test]
fn the_listener_drives_a_real_desktop_browser_through_a_login_and_delivers_the_captured_cookies() {
    let chrome = chrome().expect("no Chromium: set WF_CHROMIUM or install one under PLAYWRIGHT_BROWSERS_PATH ");
    // Given a site that sets a session cookie and shows a consent banner and an email field, a delivery sink, and the desktop's
    // Chromium (what `s6-setuidgid <user> sh -c 'exec chromium "$1"'` starts) headless on a known CDP port
    let c = Container::new();
    let site = Recorder::start(|req| {
        if req.url.starts_with("/login") {
            Answer {
                status: 200,
                headers: vec![("set-cookie".into(), "SID=abc; Path=/".into()), ("set-cookie".into(), "csrftoken=xyz; Path=/".into()), ("content-type".into(), "text/html".into())],
                body: b"<!doctype html><meta name=viewport content=\"width=device-width,initial-scale=1\"><body><button onclick=\"this.remove()\">Reject all</button><form><input type=\"email\" name=\"email\"></form></body>".to_vec(),
            }
        } else {
            ok("ok")
        }
    });
    let sink = Recorder::start(|_| ok("{}"));
    let cdp_port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    c.stub("s6-setuidgid", "shift\nexec \"$@\"");
    let dir = c.dir.path().display().to_string();
    c.stub("chromium", &format!("echo $$ > \"{dir}/chrome.pid\"; exec \"{chrome}\" --headless=new --no-sandbox --disable-gpu --remote-debugging-port={cdp_port} --user-data-dir=\"{dir}/profile\" \"$@\""));
    let l = c.up(&[("VNC_AUTH_CDP_ENDPOINT", Some(&format!("http://127.0.0.1:{cdp_port}"))), ("SINK_URL", Some(&format!("http://127.0.0.1:{}", sink.port))), ("SINK_SECRET", Some("sink-secret"))]);
    let spec = |id: &str, require: Value, deliver: Value| json!({ "spec": { "id": id, "loginUrl": format!("http://127.0.0.1:{}/login", site.port), "authErrorPatterns": ["401"], "capture": { "kind": "cookies", "urls": [format!("http://127.0.0.1:{}", site.port)], "require": require }, "deliver": deliver } });
    let kill_chrome = || {
        if let Some(pid) = std::fs::read_to_string(format!("{dir}/chrome.pid")).ok().and_then(|t| t.trim().parse::<i32>().ok()) {
            let _ = std::process::Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
    };

    // When a login-URL session starts with no browser running
    let started = l.authed("/auth/start", spec("site", json!(["SID", "csrftoken"]), json!({ "kind": "http", "url": "${SINK_URL}/store", "headers": { "x-sink-secret": "${SINK_SECRET}" }, "jsonBody": { "cookie": "${credential}" } }))).json();
    let (session, link) = (text(&started["sessionId"]), token_of(&started["linkUrl"]));
    l.wait_for("vnc_auth.desktop_launcher.navigated", Duration::from_secs(60));
    // Then the desktop's Chromium is cold-started at the page, the consent banner is rejected on the human's behalf, and the
    // email field is prefilled
    assert!(site.seen().iter().any(|r| r.url == "/login"));
    let checked = l.wait_for("vnc_auth.desktop_launcher.cookie_banner_checked", Duration::from_secs(30));
    assert_eq!((text(&checked["dismissed"]), text(&checked["action"]), text(&checked["label"])), ("true".into(), "reject".into(), "Reject all".into()));
    assert_eq!(text(&l.wait_for("vnc_auth.desktop_launcher.prefilled", Duration::from_secs(20))["result"]), "{\"email\":true}");

    // When the viewer asks for a frame and sends a tap, a scroll, a key and a key it cannot send
    let input = |event: &str| fetch(l.gate, "POST", &format!("/input?t={link}"), &[("content-type", "application/json")], Some(event)).status;
    let frame = l.gate(&format!("/frame?t={link}"), &[]);
    let sent = [input(r#"{"type":"tap","x":20,"y":20}"#), input(r#"{"type":"scroll","x":20,"y":20,"dy":40}"#), input(r#"{"type":"key","key":"Enter"}"#), input(r#"{"type":"key","key":"F13"}"#)];
    // Then the frame is a JPEG of the whole phone viewport, flagged editable while the prefilled email field holds the focus, and
    // the events are 204 (400 for the unsupported key)
    assert_eq!((frame.status, frame.header("content-type"), frame.header("x-editable")), (200, Some("image/jpeg"), Some("1")));
    assert_eq!(&frame.body[..3], &[0xFF, 0xD8, 0xFF], "a JPEG");
    assert_eq!(jpeg_size(&frame.body), (393, 852), "the whole phone viewport, not the headless window");
    assert!(frame.header("x-frame-seq").is_some_and(|n| n.parse::<u64>().is_ok_and(|n| n >= 1)), "every frame is numbered for the long poll");
    assert_eq!(sent, [204, 204, 204, 400]);

    // When an allowlisted magic link is launched
    let launched = l.authed("/auth/launch-url", json!({ "url": "https://claude.ai/magic-link#frag-9k2x" }));
    // Then it is accepted and its fragment never reaches the log
    assert_eq!((launched.status, launched.json()["ok"].clone()), (200, json!(true)));

    // When the human has finished and the session is completed
    let done = l.authed("/auth/done", json!({ "sessionId": session }));
    // Then the required cookies are read out of the browser and delivered with the spec's own headers
    assert_eq!((done.status, done.json()), (200, json!({ "ok": true, "persisted": true })));
    let delivered = sink.seen();
    assert_eq!(delivered.len(), 1);
    assert_eq!((delivered[0].method.as_str(), delivered[0].url.as_str(), delivered[0].headers["x-sink-secret"].as_str()), ("POST", "/store", "sink-secret"));
    assert_eq!(serde_json::from_str::<Value>(&delivered[0].body).unwrap(), json!({ "cookie": "SID=abc; csrftoken=xyz" }));

    // When a session requires a cookie the browser never got, or delivers to a variable the listener lacks
    let missing = l.authed("/auth/start", spec("site-missing", json!(["SID", "NOPE"]), json!({ "kind": "http", "url": "${SINK_URL}/store" }))).json();
    let missing_done = l.authed("/auth/done", json!({ "sessionId": missing["sessionId"] }));
    let unset = l.authed("/auth/start", spec("site-env", json!(["SID"]), json!({ "kind": "http", "url": "${SINK_URL}/store", "headers": { "authorization": "Bearer ${NOT_SET_ANYWHERE}" } }))).json();
    let unset_done = l.authed("/auth/done", json!({ "sessionId": unset["sessionId"] }));
    // Then each is 502 naming the cookie or the variable, and nothing more is delivered
    assert_eq!(missing_done.status, 502);
    assert_eq!((missing_done.json()["error"].clone(), missing_done.json()["detail"].clone()), (json!("capture completed but the credential could not be stored"), json!("no session cookie found in the login browser: missing NOPE")));
    assert_eq!(unset_done.status, 502);
    assert!(unset_done.json()["detail"].to_string().contains("${NOT_SET_ANYWHERE}"), "{}", unset_done.text());
    assert_eq!(sink.seen().len(), 1);

    // And no link token, cookie value, trigger secret, delivery secret or link fragment ever reached the log
    let everything = Value::Array(l.logs()).to_string();
    assert!(link.len() > 30);
    for secret in [link.as_str(), "csrftoken=xyz", "SID=abc", SECRET, "sink-secret", "frag-9k2x"] {
        assert!(!everything.contains(secret), "{secret} reached the log");
    }
    kill_chrome();
}

/// A headless Chromium on `url` with its debugging port, killed at the end of the test.
struct Browser {
    child: std::process::Child,
    endpoint: String,
}

impl Browser {
    fn on(url: &str, profile: &std::path::Path) -> Browser {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut command = std::process::Command::new(chrome().expect("no Chromium: set WF_CHROMIUM or install one under PLAYWRIGHT_BROWSERS_PATH "));
        command.args(["--headless=new", "--no-sandbox", "--disable-gpu", &format!("--remote-debugging-port={port}"), &format!("--user-data-dir={}", profile.display()), url]);
        let child = command.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let endpoint = format!("http://127.0.0.1:{port}");
        waits::wait_until("the browser's debugging port", Duration::from_secs(60), || cdp::attached::browser_ws_url(&endpoint).ok()).unwrap();
        Browser { child, endpoint }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn a_running_browser_is_shown_to_whoever_has_the_link_until_its_page_is_signed_in_or_the_run_is_stopped() {
    // Given a browser on this machine at a site's sign-in page, where one tap anywhere signs in
    let c = Container::new();
    let site = Recorder::start(|req| Answer {
        status: 200,
        headers: vec![("content-type".into(), "text/html".into())],
        body: if req.url.starts_with("/home") { b"home".to_vec() } else { b"<!doctype html><body style=\"height:100vh\" onclick=\"location.href='/home?session=s3cret'\">sign in</body>".to_vec() },
    });
    let home = format!("http://127.0.0.1:{}/home", site.port);
    let browser = Browser::on(&format!("http://127.0.0.1:{}/login", site.port), &c.dir.path().join("profile"));
    let log = c.dir.path().join("tailscale.log");
    // And a machine whose tailnet still has the note an earlier sign-in left, beside a route of something else
    let routes = json!({ "Web": {
        "mac.tail1234.ts.net:4001": { "Handlers": { "/": { "Text": SIGNED_IN } } },
        "mac.tail1234.ts.net:4002": { "Handlers": { "/": { "Proxy": "http://127.0.0.1:4002" } } },
    } });
    c.stub("tailscale", &format!("case \"$1 $2\" in 'status --json') echo '{{\"Self\":{{\"DNSName\":\"mac.tail1234.ts.net.\"}}}}';; 'serve status') echo '{routes}';; *) echo \"$@\" >> '{}';; esac", log.display()));
    let show = || spawn_wf(&["secret", "login", "show", "--cdp", &browser.endpoint, "--until", &home], &RunOpts::default().bin_dir(&c.bin).cwd(c.dir.path()));
    let line = |out: &str, key: &str| logs_of(out).into_iter().find(|l| l.get(key).is_some());
    let opened = |run: &crate::support::Spawned| {
        let link = waits::wait_until("the link", Duration::from_secs(30), || line(&run.out(), "link")).unwrap_or_else(|e| panic!("{e}: {}", run.out()))["link"].clone();
        let port: u16 = link.as_str().and_then(|l| l.strip_prefix("https://mac.tail1234.ts.net:")).and_then(|l| l.split('/').next()).and_then(|p| p.parse().ok()).unwrap_or_else(|| panic!("{link}"));
        (port, token_of(&link))
    };

    // When it is shown, and the run is stopped before anyone signed in
    let mut stopped = show();
    let (first, _) = opened(&stopped);
    stopped.signal("TERM");
    // Then the run ends, its route is closed, and of the others only the old note is
    assert_eq!(stopped.wait(Duration::from_secs(20)), Some(143), "{}", stopped.out());
    assert_eq!(c.tailscale_calls(), ["serve --https=4001 off".to_string(), format!("serve --bg --https={first} http://127.0.0.1:{first}"), format!("serve --https={first} off")]);

    // When it is shown again, and a person opens the link and taps the page
    let mut run = show();
    let (port, token) = opened(&run);
    let refused = fetch(port, "GET", "/frame", &[], None).status;
    let frame = fetch(port, "GET", &format!("/frame?t={token}"), &[], None);
    let tapped = fetch(port, "POST", &format!("/input?t={token}"), &[], Some(r#"{"type":"tap","x":60,"y":60}"#)).status;
    // Then the page was a picture for the link alone, and the tap reached it
    assert_eq!((refused, frame.status, &frame.body[..3], tapped), (403, 200, &[0xFF, 0xD8, 0xFF][..], 204));
    // And the run ends saying where the page is, without what its address carries, and the link says it is over
    assert_eq!(run.wait(Duration::from_secs(30)), Some(0), "{}", run.out());
    assert_eq!(line(&run.out(), "at").unwrap()["at"], json!(home), "{}", run.out());
    assert!(!run.out().contains("s3cret"), "{}", run.out());
    assert_eq!(c.tailscale_calls().last(), Some(&format!("serve --bg --https={port} text:{SIGNED_IN}")));
}

#[test]
fn an_open_viewer_says_the_sign_in_is_over_or_the_link_is_closed() {
    // Given the viewer as a shown browser serves it, on a machine without a tailnet
    let c = Container::new();
    c.stub("tailscale", "exit 1");
    let site = Recorder::start(|_| Answer { status: 200, headers: vec![], body: b"sign in".to_vec() });
    let browser = Browser::on(&format!("http://127.0.0.1:{}/", site.port), &c.dir.path().join("profile"));
    let run = spawn_wf(&["secret", "login", "show", "--cdp", &browser.endpoint, "--until", "https://never.example"], &RunOpts::default().bin_dir(&c.bin).cwd(c.dir.path()));
    let link = waits::wait_until("the link", Duration::from_secs(30), || logs_of(&run.out()).into_iter().find_map(|l| l["link"].as_str().map(String::from))).unwrap();
    let port: u16 = link.strip_prefix("http://127.0.0.1:").and_then(|l| l.split('/').next()).and_then(|p| p.parse().ok()).unwrap_or_else(|| panic!("{link}"));
    let served = |path: &str| fetch(port, "GET", &format!("{path}?t={}", token_of(&json!(link))), &[], None).body;
    let (viewer, keyboard) = (served("/"), served("/keyboard.js"));
    let mut page = cdp::attached::Attached::attach(&browser.endpoint).unwrap();
    for (status, answer, said) in [(200, SIGNED_IN, SIGNED_IN), (404, "404 page not found", "This link is closed. You can close this page.")] {
        // When the open viewer asks for its next picture, and what tailscale has at the link by then answers
        let (viewer, keyboard) = (viewer.clone(), keyboard.clone());
        let tailnet = Recorder::start(move |req| {
            let (status, kind, body) = match req.url.split('?').next() {
                Some("/") => (200, "text/html; charset=utf-8", viewer.clone()),
                Some("/keyboard.js") => (200, "text/javascript", keyboard.clone()),
                _ => (status, "text/plain; charset=utf-8", answer.into()),
            };
            Answer { status, headers: vec![("content-type".into(), kind.into())], body }
        });
        page.navigate(&format!("http://127.0.0.1:{}/?t=x", tailnet.port)).unwrap();
        // Then those words are all it shows
        waits::wait_until("the viewer to say it", Duration::from_secs(20), || page.eval("document.body.innerText").ok().filter(|text| text == said)).unwrap();
    }
}
