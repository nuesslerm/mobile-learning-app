use crate::browser_support::{parse, line, browser_session, serve_page};
use crate::support::{Aux, BrowserSession};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const STATE_PAGE: &str = "<!doctype html><title>app</title><body style=\"margin:0\">\n<a id=\"l\" target=\"_blank\" href=\"https://example.com/x\" style=\"display:block;padding:20px\">link</a>\n<button id=\"w\" onclick=\"window.open('/rel')\" style=\"margin:20px;padding:10px\">win</button>\n<button id=\"n\" onclick=\"window.open('https://example.org/y','_blank','noopener')\" style=\"margin:20px;padding:10px\">noopener</button>\n</body>";

#[test]
fn given_two_browser_devices_when_one_loads_many_requests_then_its_recent_activity_stays_bounded_and_separate() {
    // Given two framed devices and a fixture that sends one failure before a burst of requests.
    let s = browser_session("wf-browser-activity-bounds-", &serve_page("<!doctype html><title>Activity</title>"));
    for (name, capture) in [("first", true), ("second", true), ("baseline", false)] {
        s.open(name, json!({ "browserActivity": capture }));
        s.rpc("navigate", json!({ "name": name, "url": s.base }));
    }

    // When one device navigates and throws, and the first and baseline run the same request burst.
    s.rpc("outerEval", json!({ "name": "first", "expression": "history.pushState({}, '', '/activity?private=hidden'); setTimeout(() => { throw new TypeError('private error'); }); new Promise(r => setTimeout(r, 0))" }));
    let initial = s.rpc("browserActivity", json!({ "name": "first" }));
    assert!(initial.as_array().unwrap().iter().any(|r| r["kind"] == "exception" && r["reason"] == "TypeError"), "{initial}");
    assert!(initial.as_array().unwrap().iter().any(|r| r["kind"] == "navigation" && r["path"] == "/activity"), "{initial}");
    assert!(!initial.to_string().contains("private"), "{initial}");
    let burst = |name: &str| {
        let r = s.rpc("outerEval", json!({ "name": name, "expression": "(async () => { const start = performance.now(); for (let i=0; i<160; i+=8) await Promise.all(Array.from({length:8}, (_, j) => fetch('/burst/' + (i+j)).then(r => r.text()))); return performance.now() - start })()" }));
        r["result"].as_str().unwrap().parse::<f64>().unwrap()
    };
    let mut baseline = Vec::new();
    let mut capture = Vec::new();
    for _ in 0..3 {
        baseline.push(burst("baseline"));
        capture.push(burst("first"));
    }
    eprintln!("browser activity fixture (160 requests, ms): disabled {baseline:?}, enabled {capture:?}");

    // Then the busy device keeps recent results and another device has none of its requests.
    let recent = s.rpc("browserActivity", json!({ "name": "first" }));
    let rows = recent.as_array().unwrap();
    assert_eq!(rows.len(), 128);
    assert!(rows.iter().any(|r| r["path"] == "/burst/159"));
    assert!(rows.iter().all(|r| r["path"].as_str().is_some_and(|p| p.starts_with("/burst/"))), "{recent}");
    let other = s.rpc("browserActivity", json!({ "name": "second" }));
    assert!(other.as_array().unwrap().iter().any(|r| r["path"] == "/page.html"), "{other}");
    assert!(!other.to_string().contains("/burst/"), "{other}");
    assert_eq!(s.rpc("browserActivity", json!({ "name": "baseline" })), json!([]));
}

#[test]
fn given_controls_with_browser_computed_names_when_hierarchy_is_interactive_then_names_and_roles_are_returned() {
    // Given visible controls named using native labels, ARIA and the contents of a button.
    let page = r#"<!doctype html><label for="query">Search query</label><input id="query" data-testid="query">
<h2 id="title">Delete exercise</h2><button aria-labelledby="title" data-testid="delete">Remove</button>
<button data-testid="save">Save</button><button data-testid="unnamed"></button>
<textarea data-testid="filled">seeded form text</textarea>"#;
    let s = browser_session("wf-browser-interactive-tree-", &serve_page(page));
    s.open("controls", json!({}));
    s.result(&["open-link", &s.base, "--device", "controls"]);

    // When the interactive and default hierarchies and the existing selector lookup are read.
    let started = std::time::Instant::now();
    let result = s.result(&["hierarchy", "--interactive", "--device", "controls"]);
    let interactive_ms = started.elapsed().as_millis();
    let started = std::time::Instant::now();
    let default = s.result(&["hierarchy", "--device", "controls"]);
    eprintln!("four-control hierarchy fixture: visible {} ms, interactive {interactive_ms} ms", started.elapsed().as_millis());
    let save = s.result(&["get-element", "--id", "save", "--device", "controls"]);
    let markup = s.result(&["hierarchy", "--markup", "--device", "controls"]);
    let pair = s.call("inspectHierarchy", json!({ "name": "controls", "markup": true, "paired": true })).unwrap();
    let cli_pair = s.result(&["hierarchy", "--paired", "--device", "controls"]);

    // Then roles and computed names are present (also for the unlabeled button), and default reads still work.
    for (id, role, name) in [
        ("query", "textbox", "Search query"),
        ("delete", "button", "Delete exercise"),
        ("save", "button", "Save"),
        ("unnamed", "button", ""),
    ] {
        assert!(result["elements"].as_array().unwrap().iter().any(|row| row["id"] == id && row["role"] == role && row["name"] == name), "{result}");
    }
    assert!(default["elements"].as_array().unwrap().iter().any(|row| row["id"] == "save" && row["bounds"].is_object() && row.get("role").is_none()), "{default}");
    assert_eq!(save["text"], "Save");

    assert_eq!(pair, json!({
        "platform": "browser", "scope": "paired", "dom": markup["elements"], "accessibility": result["elements"]
    }));
    assert_eq!(cli_pair, pair);
    let rows = pair["dom"].as_array().unwrap();
    for (id, empty) in [("query", true), ("filled", false)] {
        let field = rows.iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(field["inputEmpty"], empty);
        assert_eq!(field["text"], "");
    }
}

#[test]
fn given_separate_hierarchy_baselines_when_a_screen_changes_then_only_its_scope_reports_the_change() {
    // Given two framed devices on the same fixture, with a spinner and an editable status.
    let page = r#"<!doctype html><p data-testid="spinner">Loading</p><button data-testid="status">Queued</button>"#;
    let s = browser_session("wf-browser-hierarchy-diff-", &serve_page(page));
    for name in ["main", "other"] {
        s.open(name, json!({}));
        s.result(&["open-link", &s.base, "--device", name]);
    }
    let diff = |name, interactive| {
        let mut args = vec!["hierarchy", "--diff", "--device", name];
        if interactive { args.push("--interactive"); }
        s.result(&args)
    };
    assert_eq!(diff("main", false)["baseline"], false);
    assert_eq!(diff("main", true)["baseline"], false);
    assert_eq!(diff("other", false)["baseline"], false);

    // When main swaps the spinner for output, relabels its button, and later moves the same elements.
    s.rpc("outerEval", json!({ "name": "main", "expression": "const spinner = document.querySelector('[data-testid=spinner]'); const output = document.createElement('p'); output.dataset.testid = 'output'; output.textContent = 'Finished'; spinner.replaceWith(output); document.querySelector('[data-testid=status]').textContent = 'Complete'" }));
    let started = std::time::Instant::now();
    let changed = diff("main", false);
    eprintln!("spinner-to-output hierarchy diff fixture: {} ms", started.elapsed().as_millis());
    let interactive = diff("main", true);
    s.rpc("outerEval", json!({ "name": "main", "expression": "document.body.style.paddingLeft = '16px'" }));

    // Then only the affected models report their changes, and a geometry-only read and the other device stay empty.
    assert_eq!(changed["baseline"], true);
    assert_eq!(changed["added"][0]["id"], "output", "{changed}");
    assert_eq!(changed["removed"][0]["id"], "spinner", "{changed}");
    assert_eq!(changed["changed"][0]["after"]["text"], "Complete", "{changed}");
    assert_eq!(interactive["changed"][0]["after"]["name"], "Complete", "{interactive}");
    for result in [diff("main", false), diff("main", true), diff("other", false)] {
        assert_eq!(result["baseline"], true);
        for field in ["added", "removed", "changed"] {
            assert_eq!(result[field], json!([]), "{result}");
        }
    }
}

#[test]
fn a_phone_framed_session_exposes_the_page_state_an_agent_inspects() {
    let s = browser_session("wf-flow-browser-state-", &serve_page(STATE_PAGE));
    let value = |method: &str, name: &str, expression: &str| parse(s.rpc(method, json!({ "name": name, "expression": expression }))["result"].as_str().unwrap());
    s.open("a", json!({}));
    s.rpc("navigate", json!({ "name": "a", "url": s.origin }));

    // When expressions run in the shell, the app frame and the outer frame
    // Then each runs in its own document
    assert_eq!((value("shellEval", "a", "typeof window.__shell"), value("eval", "a", "document.title"), value("outerEval", "a", "document.title")), (json!("object"), json!("app"), json!("app")));
    assert_eq!(value("eval", "a", "typeof window.__shell"), json!("undefined"));

    // When links and window.open calls are tapped, and the list is read, cleared and read again
    for r in ["#l", "#w", "#n"] {
        s.rpc("tap", json!({ "name": "a", "ref": r }));
    }
    let opened = |clear: bool| s.rpc("openedUrls", json!({ "name": "a", "clear": clear }))["urls"].as_array().unwrap().clone();
    let urls = opened(false);
    let cleared = opened(true);
    // Then each URL is listed with how it was opened, recorded instead of opened
    let shape: Vec<Value> = urls.iter().map(|u| json!({ "url": u["url"], "via": u["via"] })).collect();
    assert_eq!(shape, [json!({ "url": "https://example.com/x", "via": "anchor" }), json!({ "url": format!("{}/rel", s.origin), "via": "window.open" }), json!({ "url": "https://example.org/y", "via": "linking" })]);
    assert!(urls.iter().all(|u| u["at"].as_f64().is_some_and(|at| at > 1e12)));
    assert_eq!((cleared.len(), opened(false).len()), (3, 0));

    // When the clipboard permissions are granted and the clipboard is set and read
    let read = s.rpc("permission", json!({ "name": "a", "kind": "clipboard-read", "state": "granted" }));
    let write = s.rpc("permission", json!({ "name": "a", "kind": "clipboard-write", "state": "granted" }));
    let set = s.rpc("clipboard", json!({ "name": "a", "set": "hello tamil" }));
    let back = s.rpc("clipboard", json!({ "name": "a" }));
    // Then the text round-trips
    assert_eq!((read, write), (json!({ "kind": "clipboard-read", "state": "granted" }), json!({ "kind": "clipboard-write", "state": "granted" })));
    assert_eq!((set, back), (json!({ "text": "hello tamil" }), json!({ "text": "hello tamil" })));

    // When an element is stroked on the iPhone
    s.rpc("eval", json!({ "name": "a", "expression": "window.log = []; for (const t of ['touchstart', 'touchmove', 'touchend']) document.addEventListener(t, (e) => window.log.push(t))" }));
    let stroked = s.rpc("stroke", json!({ "name": "a", "ref": "#w", "indicator": false, "points": [{ "x": 0.1, "y": 0.5 }, { "x": 0.9, "y": 0.5 }] }));
    let log: Vec<String> = serde_json::from_str(value("eval", "a", "JSON.stringify(window.log)").as_str().unwrap()).unwrap();
    // Then the app sees a finger
    assert_eq!(stroked["pointer"], "touch");
    assert!(log[0] == "touchstart" && log.last().unwrap() == "touchend" && log.iter().filter(|t| *t == "touchmove").count() > 2, "{log:?}");

    // When a page that spends 60 ms on every touch move has a scroller, and is swiped for 600 ms and flung for 120 ms
    s.rpc("eval", json!({ "name": "a", "expression": "document.body.insertAdjacentHTML('beforeend', '<div id=wf-sc style=\"position:fixed;top:150px;left:0;width:300px;height:300px;overflow:auto\"><div style=\"height:20000px\"></div></div>'); window.swipeLog = []; for (const t of ['touchstart', 'touchmove', 'touchend']) document.addEventListener(t, () => { window.swipeLog.push(t); if (t === 'touchmove') { const end = performance.now() + 60; while (performance.now() < end); } }, { passive: false })" }));
    let swiped = s.rpc("swipe", json!({ "name": "a", "from": { "x": 150, "y": 400 }, "dx": 0, "dy": -150, "durationMs": 600, "indicator": false }));
    let log: Vec<String> = serde_json::from_str(value("eval", "a", "JSON.stringify(window.swipeLog)").as_str().unwrap()).unwrap();
    let flung = s.rpc("swipe", json!({ "name": "a", "from": { "x": 150, "y": 400 }, "dx": 0, "dy": -150, "durationMs": 120, "indicator": false }));
    // Then the drag keeps its pace with fewer moves, as a touchscreen coalesces them (600 ms and the 120 ms rest, not 36 moves
    // of 60 ms) and stops under the finger; the fling keeps every frame's stamp, so the content coasts past the finger
    assert_eq!(swiped["pointer"], "touch");
    assert!(swiped["ms"].as_u64().unwrap() < 1100, "{swiped}");
    assert!(log[0] == "touchstart" && log.last().unwrap() == "touchend" && log.iter().filter(|t| *t == "touchmove").count() >= 3, "{log:?}");
    assert!(swiped["scrolled"]["dy"].as_f64().unwrap() <= 160.0, "{swiped}");
    assert!(flung["scrolled"]["dy"].as_f64().unwrap() > 300.0, "{flung}");

    // When the page inserts a button the moment its ref is looked up, so no frame has laid it out yet, and the ref is tapped
    s.rpc("eval", json!({ "name": "a", "expression": "window.__wfRefs = { get e1() { document.body.insertAdjacentHTML('beforeend', '<button id=wf-new onclick=\"window.newTapped = true\" style=\"position:fixed;top:200px;left:0;width:200px;height:40px\">new</button>'); return document.getElementById('wf-new'); } }" }));
    let fresh = s.call("tap", json!({ "name": "a", "ref": "e1" }));
    // Then the tap finds its box and lands on it
    assert!(fresh.is_ok() && value("eval", "a", "JSON.stringify(window.newTapped === true)") == json!("true"), "{fresh:?}");

    // When an input is focused by a tap, a plain area is tapped, and the page blurs the input
    let visible = || value("shellEval", "a", "JSON.stringify(window.__shell.getStatus().keyboardVisible)");
    let becomes = |want: &str| waits::wait_until(&format!("the keyboard reads {want}"), Duration::from_secs(10), || Some(visible()).filter(|v| v == want)).unwrap_or_else(|_| visible());
    s.rpc("eval", json!({ "name": "a", "expression": "document.body.insertAdjacentHTML('beforeend', '<input id=wf-t style=position:fixed;top:0;left:0;width:200px;height:40px><div id=wf-d style=position:fixed;top:100px;left:0;width:200px;height:40px>plain</div>')" }));
    s.rpc("tap", json!({ "name": "a", "ref": "#wf-t" }));
    let shown = becomes("true");
    s.rpc("tap", json!({ "name": "a", "ref": "#wf-d" }));
    let kept = value("eval", "a", "JSON.stringify(document.activeElement.id)");
    let after_plain = visible();
    s.rpc("eval", json!({ "name": "a", "expression": "document.getElementById('wf-t').blur()" }));
    // Then the keyboard stays up past the plain tap, as on Android (the input keeps the focus the keyboard follows), and goes down with the blur
    assert_eq!((shown, kept, after_plain, becomes("false")), (json!("true"), json!("\"wf-t\""), json!("true"), json!("false")));

    // When the iPhone switches to a landscape Pixel 8
    let switched = s.rpc("setDevice", json!({ "name": "a", "device": "pixel-8", "orientation": "landscape" }));
    // Then the app frame is resized, rotated and Android-identified, keeping the scale the browser launched with
    assert_eq!(switched, json!({ "device": "pixel-8", "orientation": "landscape" }));
    assert_eq!(value("eval", "a", "JSON.stringify({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio, plat: navigator.platform, ua: navigator.userAgent.includes(\"Pixel 8\") })"), json!("{\"w\":915,\"h\":412,\"dpr\":3,\"plat\":\"Linux armv81\",\"ua\":true}"));

    // When a plain device is started and opens the page
    s.wf(&["start-device", "--device", "plain", "--plain"]);
    s.wf(&["open-link", &s.origin, "--device", "plain"]);
    // Then it loads directly without the device frame
    assert_eq!((value("eval", "plain", "document.title"), value("eval", "plain", "typeof window.__shell")), (json!("app"), json!("undefined")));
    assert!(s.result(&["list-devices"])["devices"].as_array().unwrap().iter().any(|b| b["name"] == "plain" && b["renderMode"] == "plain"));

    // When a device records, taps and stops recording
    s.wf(&["start-device", "--device", "v"]);
    s.wf(&["open-link", &s.origin, "--device", "v"]);
    let video = s.root.path().join("v.mp4").display().to_string();
    s.result(&["start-recording", &video, "--device", "v"]);
    s.result(&["tap-on", "--text", "win", "--device", "v"]);
    // check-taps looks for the dot in the 1500 ms after the tap: a loaded recorder that stops right after it has no such frame
    waits::pace("the recorder to cover the tap dot window", Duration::from_millis(1600));
    let files = s.result(&["stop-recording", "--device", "v"]);
    let check = s.wf(&["check-taps", &video]);
    // Then the recording and its input log are written, and check-taps finds the tap's indicator
    assert_eq!(files, json!({ "files": [video] }));
    assert!(std::fs::metadata(&video).unwrap().len() > 1000);
    assert!(Path::new(&video.replace(".mp4", ".inputs.jsonl")).exists());
    assert_eq!((check.exit_code, line(&check)["result"]["pass"].clone()), (0, json!(true)), "{}", check.stdout);

    // When a page asks for the microphone with an audio file, and the file is missing or not a WAV
    let wav = s.repo.join("tone.wav");
    assert!(Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=1"]).arg(&wav).status().unwrap().success());
    std::fs::write(s.repo.join("tone.mp3"), "x").unwrap();
    let missing = s.try_open("m", json!({ "audioFile": s.repo.join("nope.wav").display().to_string() }));
    let not_wav = s.try_open("n", json!({ "audioFile": s.repo.join("tone.mp3").display().to_string() }));
    s.open("mic", json!({ "audioFile": wav.display().to_string() }));
    s.rpc("navigate", json!({ "name": "mic", "url": s.origin }));
    let tracks = s.rpc("eval", json!({ "name": "mic", "expression": "navigator.mediaDevices.getUserMedia({ audio: true }).then((s) => s.getAudioTracks().length)" }));
    // Then the page gets a stream, and the others are refused
    assert!(missing.as_ref().unwrap_err().contains("--audio-file not found") && not_wav.as_ref().unwrap_err().contains("--audio-file must be a .wav"), "{missing:?} {not_wav:?}");
    assert!(tracks.to_string().contains('1'), "{tracks}");

    // When a page answers 401 and the session has HTTP credentials
    let auth = Aux::spawn("require('http').createServer((q,r)=>{const ok=q.headers.authorization==='Basic '+Buffer.from('u:p').toString('base64');if(!ok){r.writeHead(401,{'WWW-Authenticate':'Basic realm=\"t\"'});return r.end('denied')}r.end('welcome u')}).listen(0,'127.0.0.1',function(){console.log(this.address().port)})");
    s.open("c", json!({ "httpCredentials": { "username": "u", "password": "p" } }));
    s.rpc("navigate", json!({ "name": "c", "url": format!("http://127.0.0.1:{}/", auth.port) }));
    let mut body = Value::String(String::new());
    for _ in 0..20 {
        if body.to_string().contains("welcome") {
            break;
        }
        if let Ok(r) = s.call("eval", json!({ "name": "c", "expression": "document.body.innerText" })) {
            body = r["result"].clone();
        }
    }
    // Then the browser retries with them and loads the page
    assert!(body.to_string().contains("welcome u"), "{body}");

    // When pages load an outside host behind HTTPS_PROXY, and a host on the tailnet
    let proxy = Aux::spawn("require('http').createServer((q,r)=>{console.log(q.url);r.end('via proxy')}).listen(0,'127.0.0.1',function(){console.log('port '+this.address().port)})");
    let proxy_url = format!("http://127.0.0.1:{}", proxy.port);
    // Chromium resets a SOCKS connection after its greeting now and then while it starts: unhandled, that killed the listener
    let mut socks = Aux::spawn("require('net').createServer(c=>{c.on('error',()=>{});c.once('data',()=>{c.write(Buffer.from([5,0]));c.once('data',r=>{console.log(r.subarray(5,5+r[4]).toString()+':'+r.readUInt16BE(5+r[4]));c.destroy()})})}).listen(0,'127.0.0.1',function(){console.log('port '+this.address().port)})");
    let socks_port = socks.port.to_string();
    // a daemon takes its egress settings from the environment it starts in, so these sessions get their own
    let egress = BrowserSession::start("wf-flow-browser-egress-", &serve_page(STATE_PAGE));
    let env = [("HTTPS_PROXY", proxy_url.as_str()), ("WF_SOCKS_PORT", socks_port.as_str())];
    // (localhost first: the proxy logs in order, so once it has logged the outside page it has logged any local one)
    for args in [&["start-device", "--device", "px"][..], &["open-link", &egress.origin, "--device", "px"], &["open-link", "http://wf-egress.example/hello", "--device", "px"], &["start-device", "--device", "t", "--tailnet"], &["open-link", "http://wf-tail.test:81/x", "--device", "t"]] {
        let r = egress.wf_env(args, &env);
        assert_eq!(r.exit_code, 0, "{args:?}: {}{}", r.stdout, r.stderr);
    }
    let (outside, tailnet) = ("http://wf-egress.example/hello".to_string(), "wf-tail.test:81".to_string());
    let _ = waits::wait_until("the proxy and the SOCKS5 listener saw their requests", Duration::from_secs(10), || (proxy.seen().contains(&outside) && socks.seen().contains(&tailnet)).then_some(()));
    // Then the outside request goes through the proxy and localhost stays direct, and Chromium asks the SOCKS5 proxy by name
    assert!(proxy.seen().contains(&outside) && !proxy.seen().iter().any(|u| u.contains("127.0.0.1")), "{:?}", proxy.seen());
    assert!(socks.seen().contains(&tailnet), "{:?} (listener running: {}); app frame: {:?}", socks.seen(), socks.running(), egress.call("eval", json!({ "name": "t", "expression": "location.href" })));

    // When a session is named after a process that no longer exists
    assert!(s.try_open("run-2147483646", json!({})).is_ok());
    let gone = waits::wait_until("the daemon reaped the session", Duration::from_secs(9), || (!s.rpc("list", json!({})).to_string().contains("run-2147483646")).then_some(())).is_ok();
    // Then the daemon reaps it and its browser
    assert!(gone, "{}", s.rpc("list", json!({})));
}
