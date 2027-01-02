use crate::browser_support::{browser_session, parse, serve_page, Attached};
use crate::support::{call_at, daemon_url, http_get};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::time::Duration;
use regex::Regex;
use std::os::unix::fs::PermissionsExt;

fn attached_summary() -> Value {
    json!({ "name": "a", "engine": "chromium", "renderMode": "plain", "devicePreset": "iphone-15-pro", "orientation": "portrait", "keyboardMode": "none", "colorScheme": "system", "video": false, "active": true, "targetUrl": null, "systemFont": null })
}

fn snapshot_text(yaml: &Value) -> String {
    Regex::new(r"\[ref=f\d+e").unwrap().replace_all(yaml["yaml"].as_str().unwrap_or_default(), "[ref=e").replace(" [active]", "")
}

fn lines(items: &[&str]) -> String {
    items.join("\n")
}

#[test]
fn given_two_devices_when_one_waits_then_other_reads_run_while_its_own_commands_stay_ordered() {
    // Given two framed devices on a fixture that can signal the start and release of a wait.
    let page = r#"<!doctype html><button data-testid="run">Run</button>"#;
    let server = serve_page(page).replace(
        "const s = http.createServer((q, r) => {",
        "let entered = false, released = false; const s = http.createServer((q, r) => { if (q.url === '/enter') { entered = true; return r.end('entered'); } if (q.url === '/entered') return r.end(String(entered)); if (q.url === '/release') { released = true; return r.end('released'); } if (q.url === '/released') return r.end(String(released));",
    );
    let s = browser_session("wf-browser-independent-queues-", &server);
    for name in ["waiting", "reading"] {
        s.open(name, json!({}));
        s.result(&["open-link", &s.base, "--device", name]);
    }
    let daemon = s.daemon();
    let host = s.origin.strip_prefix("http://").unwrap();
    let (waiting, reading) = ("waiting", "reading");
    let started = std::time::Instant::now();
    s.result(&["hierarchy", "--device", reading]);
    let idle_ms = started.elapsed().as_millis();

    // When A waits for release and a read is queued on each device.
    std::thread::scope(|threads| {
        let waiting_rpc = threads.spawn(|| call_at(&daemon, "waitObserve", json!({
            "name": waiting, "outer": true, "timeout": 3000,
            "expression": "void (async () => { const stop = performance.now() + 2500; await fetch('/enter'); while (performance.now() < stop && await (await fetch('/released')).text() === 'false') await new Promise(r => setTimeout(r, 30)); window.waitFinished = true; window.__wfWaitDone('done'); })()",
        })));
        crate::support::wait_until(Duration::from_secs(5), "device A to enter its wait", || http_get(host, "/entered").1 == "true");
        let same_device = threads.spawn(|| call_at(&daemon, "outerEval", json!({ "name": waiting, "expression": "window.waitFinished === true" })));
        let started = std::time::Instant::now();
        let read = s.result(&["hierarchy", "--device", reading]);
        let busy_ms = started.elapsed().as_millis();
        let independent = !waiting_rpc.is_finished();
        http_get(host, "/release");

        // Then B reads its page before A is released, while A observes its own wait before its queued read.
        assert_eq!(waiting_rpc.join().unwrap().unwrap()["result"], "done");
        assert_eq!(same_device.join().unwrap().unwrap()["result"], "true");
        assert!(read["elements"].as_array().unwrap().iter().any(|element| element["id"] == "run"));
        eprintln!("two-device hierarchy fixture: idle {idle_ms} ms, other device waiting {busy_ms} ms");
        assert!(independent, "device B read took {busy_ms} ms with A waiting, compared with {idle_ms} ms idle");
    });

    // The daemon stops both devices and releases its registration.
    let stopped = s.wf(&["stop"]);
    assert_eq!(stopped.exit_code, 0, "{}{}", stopped.stdout, stopped.stderr);
    assert!(daemon_url(&s.reg_dir).is_none());
}

#[test]
fn a_browser_the_daemon_launches_is_given_no_flag_that_trusts_an_insecure_origin() {
        let a = Attached::start();
    // Given a Chromium that only records the command line it was started with, then exits
    let (log, stub) = (a.repo.join("chromium-args.txt"), a.repo.join("chromium-stub.sh"));
    std::fs::write(&stub, format!("#!/bin/sh\necho \"$@\" >> \"{}\"\nexit 1\n", log.display())).unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    // When the daemon is asked to open a browser of its own
    let opened = call_at(&a.daemon(&[("WF_CHROMIUM", stub.to_str().unwrap())]), "open", json!({ "name": "b", "renderMode": "plain" }));
    // Then it launched the stub with its usual flags and none that treats an origin as secure: a page served over plain http from
    // anywhere but loopback has no microphone or camera, as on a phone
    assert!(opened.as_ref().is_err_and(|e| e.contains("exited before opening its DevTools port")), "{opened:?}");
    let args = std::fs::read_to_string(&log).unwrap();
    assert!(args.contains("--autoplay-policy=no-user-gesture-required") && args.contains("--disable-dev-shm-usage"), "{args}");
    assert!(!args.contains("unsafely-treat-insecure-origin-as-secure"), "{args}");
}

#[test]
fn an_attached_session_reads_pages_and_manages_its_lifecycle() {
    let a = Attached::start();

    // When the session attaches, navigates and evaluates
    let opened = a.open();
    let nav = a.go("data:text/html,<title>t</title>");
    // Then the summary comes back in its field order, and values come back as JSON (undefined as null)
    let summary = opened.unwrap();
    assert_eq!((summary.clone(), summary.as_object().unwrap().keys().collect::<Vec<_>>()), (attached_summary(), attached_summary().as_object().unwrap().keys().collect::<Vec<_>>()));
    assert_eq!(nav, Ok(json!({ "navigated": "data:text/html,<title>t</title>" })));
    assert_eq!((a.eval("document.title"), a.eval("({a:1,b:[1,2]})"), a.eval("undefined")), ("\"t\"".to_string(), "{\"a\":1,\"b\":[1,2]}".to_string(), "null".to_string()));

    // When the sessions and the daemon are listed
    a.go("data:text/html,<p>x</p>").unwrap();
    let mut listed = attached_summary();
    listed["targetUrl"] = json!("data:text/html,<p>x</p>");
    let status = parse(&a.wf(&["status"]).stdout);
    let devices = parse(a.wf(&["list-devices"]).stdout.trim())["result"].clone();
    // Then the session shows its target URL and the daemon its URL and browsers
    assert_eq!(a.rpc("list", json!({})), json!([listed]));
    assert_eq!(devices["devices"], json!([listed]));
    assert!(Regex::new(r"^http://127\.0\.0\.1:\d+$").unwrap().is_match(status["url"].as_str().unwrap()));
    assert_eq!((status["activeBrowserName"].clone(), status["browserCount"].clone()), (json!("a"), json!(1)));
    assert_eq!(a.rpc("cookies", json!({})), json!({ "cookies": [] }));

    // When a page is screenshotted and scrolled
    a.go("data:text/html,<body style=\"margin:0;background:teal\"><div style=\"height:3000px\"></div>").unwrap();
    let shot = a.rpc("screenshot", json!({}));
    let scrolled = a.rpc("scroll", json!({ "x": 0, "y": 300 }));
    a.rpc("scroll", json!({ "x": 0, "y": 50 }));
    // Then a PNG lands under .screenshots, and the window moves by the amounts asked for
    let path = shot["path"].as_str().unwrap();
    assert!(Regex::new(r"/\.screenshots/app-0001-\d{4}-\d\d-\d\dT\d\d-\d\d-\d\d-\d{3}Z\.png$").unwrap().is_match(path), "{path}");
    assert_eq!(&std::fs::read(path).unwrap()[1..4], b"PNG");
    assert_eq!((scrolled["scrolled"].clone(), a.eval("window.scrollY")), (json!({ "x": 0, "y": 300 }), "350".to_string()));

    // When pages with structure, labels, states and tables are described
    a.go("data:text/html,<h1>Title</h1><button>Go</button><a href=\"/x\">link</a><input placeholder=\"name\"><ul><li>one</li><li>two</li></ul><p>para <b>bold</b></p>").unwrap();
    let simple = snapshot_text(&a.rpc("snapshot", json!({})));
    a.go("data:text/html,<nav><a href=\"/a\">A</a> <a href=\"/b\">B</a></nav><main><h2>Sec</h2><label>Email <input type=email value=\"x@y\"></label><input type=checkbox checked aria-label=\"agree\"><select aria-label=\"pick\"><option>one<option selected>two</select><textarea aria-label=\"t\">hi</textarea><img alt=\"logo\" src=\"x.png\"><button disabled>Off</button><div role=dialog aria-label=\"D\"><span>in dialog</span></div><div hidden>hidden</div><div style=\"display:none\">none</div>text node<table><tr><th>H</th></tr><tr><td>C</td></tr></table></main>").unwrap();
    let rich = snapshot_text(&a.rpc("snapshot", json!({})));
    // Then roles, names, states and refs are printed, hidden content left out
    assert_eq!(simple, lines(&["- generic [ref=e1]:", "  - heading \"Title\" [level=1] [ref=e2]", "  - button \"Go\" [ref=e3]", "  - link \"link\" [ref=e4] [cursor=pointer]:", "    - /url: /x", "  - textbox \"name\" [ref=e5]", "  - list [ref=e6]:", "    - listitem [ref=e7]: one", "    - listitem [ref=e8]: two", "  - paragraph [ref=e9]: para bold"]));
    assert_eq!(
        rich,
        lines(&[
            "- generic [ref=e1]:", "  - navigation [ref=e2]:", "    - link \"A\" [ref=e3] [cursor=pointer]:", "      - /url: /a", "    - link \"B\" [ref=e4] [cursor=pointer]:", "      - /url: /b", "  - main [ref=e5]:", "    - heading \"Sec\" [level=2] [ref=e6]", "    - generic [ref=e7]:", "      - text: Email", "      - textbox \"Email\" [ref=e8]: x@y",
            "    - checkbox \"agree\" [checked] [ref=e9]", "    - combobox \"pick\" [ref=e10]:", "      - option \"one\"", "      - option \"two\" [selected]", "    - textbox \"t\" [ref=e11]: hi", "    - img \"logo\" [ref=e12]", "    - button \"Off\" [disabled] [ref=e13]", "    - dialog \"D\" [ref=e14]: in dialog", "    - text: text node",
            "    - table [ref=e15]:", "      - rowgroup [ref=e16]:", "        - row [ref=e17]:", "          - columnheader \"H\" [ref=e18]", "        - row [ref=e19]:", "          - cell \"C\" [ref=e20]"
        ])
    );

    // Given two icon-only controls, when the caller requests hints
    a.go(r#"data:text/html,<button><svg class="lucide lucide-plus" width="24" height="24"><circle r="8"/></svg></button><button><svg class="lucide lucide-history" style="display:none"></svg></button>"#).unwrap();
    let plain = snapshot_text(&a.rpc("snapshot", json!({})));
    let hinted = snapshot_text(&a.rpc("snapshot", json!({ "controlHints": true })));
    // Then only the visible glyph annotates its existing ref.
    assert!(hinted.contains("button [icon=plus] [ref="));
    assert!(!hinted.contains("history"));
    assert_eq!(hinted.replace(" [icon=plus]", ""), plain);

    // Given a chat title with punctuation, when reading its control hint, then the full name round-trips.
    a.go("data:text/html,<button>Chat</button>").unwrap();
    let title = r#"Open "Files" in A\B [disabled]"#;
    let quoted = json!(title).to_string();
    a.eval(&format!("document.querySelector('button').textContent = {quoted}"));
    let hinted = snapshot_text(&a.rpc("snapshot", json!({ "controlHints": true })));
    assert!(hinted.contains(&format!("button {quoted} [ref=")), "{hinted}");

    // Given overlapping controls, when the menu opens, then only its exposed target can receive the ref tap.
    a.go(r#"data:text/html,<button style="position:absolute;inset:0 auto auto 0">Project actions</button><button role="menuitem" style="position:absolute;inset:0 auto auto 0;width:180px"><span>History</span></button>"#).unwrap();
    let overlap = snapshot_text(&a.rpc("snapshot", json!({ "controlHints": true })));
    assert!(overlap.contains("button \"Project actions\" [covered]"), "{overlap}");
    assert!(overlap.contains("menuitem \"History\" [ref="), "{overlap}");
    assert!(!snapshot_text(&a.rpc("snapshot", json!({}))).contains("[covered]"));

    // Given a popup with layout-only wrappers, when it opens, then the controller sees its state and nested choices.
    a.go(r#"data:text/html,<button aria-expanded="false" onclick="this.setAttribute('aria-expanded','true'); document.querySelector('section').hidden=false">Actions</button><section hidden role="presentation"><div role="none"><div role="menu"><button role="menuitem">Add project</button><button role="menuitemcheckbox" aria-checked="true">Show closed chats</button></div></div></section>"#).unwrap();
    let closed = snapshot_text(&a.rpc("snapshot", json!({ "controlHints": true })));
    assert!(closed.contains("button \"Actions\" [expanded=false]"));
    assert!(!closed.contains("Add project"));
    let button = Regex::new(r#"button "Actions".*?\[ref=(e\d+)\]"#).unwrap().captures(&closed).unwrap()[1].to_owned();
    a.rpc("tap", json!({ "ref": button }));
    let opened = snapshot_text(&a.rpc("snapshot", json!({ "controlHints": true })));
    assert!(opened.contains("[expanded=true]") && opened.contains("menuitem \"Add project\" [ref="), "{opened}");
    assert!(opened.contains("menuitemcheckbox \"Show closed chats\" [checked] [ref="), "{opened}");

    // When a page cut off at the right edge is checked for clipping
    a.go("data:text/html,<body style=\"margin:0\"><button class=ok style=\"width:100px;height:30px\">ok</button><button class=cut style=\"position:absolute;top:60px;left:99999px;width:100px;height:30px\">cut</button>").unwrap();
    let clipping = a.rpc("checkClipping", json!({}));
    // Then only the cut control is reported with its geometry
    let classes: Vec<&str> = clipping["clipped"].as_array().unwrap().iter().map(|c| c["cls"].as_str().unwrap()).collect();
    assert!(classes.contains(&"cut") && !classes.contains(&"ok"), "{clipping}");
    assert!(clipping["clippedCount"].as_f64() == Some(classes.len() as f64) && clipping["checked"].as_f64() >= clipping["clippedCount"].as_f64());

    // When the same name is opened twice, an unknown name is used, a closed port is navigated to, and a script throws
    let twice = a.open();
    let unknown = a.call("navigate", json!({ "name": "zz", "url": "about:blank" }));
    let closed_port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let refused = a.go(&format!("http://127.0.0.1:{closed_port}/"));
    let thrown = a.call("eval", json!({ "expression": "(() => { throw new Error('kaboom') })()" }));
    // Then each fails naming the browser, the known names, the net error or the thrown error
    assert!(twice.as_ref().unwrap_err().contains("Browser \"a\" already exists"), "{twice:?}");
    assert!(unknown.as_ref().unwrap_err().contains("No browser named \"zz\" (known: a)"), "{unknown:?}");
    assert!(Regex::new(r"^page\.goto: net::ERR_CONNECTION_REFUSED at ").unwrap().is_match(refused.as_ref().unwrap_err()), "{refused:?}");
    assert!(thrown.as_ref().unwrap_err().contains("kaboom"), "{thrown:?}");

    // When the device is stopped, opened again, and the daemon stopped
    let close = parse(a.wf(&["stop-device", "--device", "a"]).stdout.trim());
    let empty = a.rpc("list", json!({}));
    let reopened = a.open().unwrap();
    let stopped = a.wf(&["stop"]);
    // Then it is gone, attaches again, and the registry forgets the daemon
    assert_eq!((close["result"].clone(), empty, reopened), (json!({ "closed": ["a"] }), json!([]), attached_summary()));
    assert_eq!(stopped.stdout, "Browser daemon stopped\n");
    let registry = parse(&std::fs::read_to_string(a.reg_dir.join("registry.json")).unwrap());
    assert!(registry["slots"].as_object().unwrap().values().all(|s| s.get("browserMcp").is_none()));
}

#[test]
fn an_idle_daemon_stops_itself_so_no_forgotten_one_holds_its_browser() {
    // Given a daemon that nothing calls
    let mut daemon = std::process::Command::new(crate::support::wf_binary())
        .arg("browser-daemon")
        .env("WF_BROWSER_SLOT", format!("idle-{}", std::process::id()))
        .env("WF_BROWSER_DAEMON_IDLE_S", "1")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // When it has been idle longer than its limit
    let status = waits::wait_until("the idle daemon stopped", Duration::from_secs(10), || daemon.try_wait().ok().flatten()).ok();
    if status.is_none() {
        let _ = daemon.kill();
    }
    // Then it has stopped by itself and said why
    let mut stderr = String::new();
    std::io::Read::read_to_string(daemon.stderr.as_mut().unwrap(), &mut stderr).unwrap();
    assert!(status.is_some_and(|s| s.success()) && stderr.contains("idle for 1 s, stopping"), "{status:?} {stderr}");
}
