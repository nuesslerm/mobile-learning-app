use crate::browser_support::{line, browser_session, serve_page};
use serde_json::{json, Value};
use std::time::Duration;
use regex::Regex;

const PHONE_PAGE: &str = "<!doctype html><title>app</title><meta name=viewport content=\"width=device-width,initial-scale=1\"><body style=\"margin:0\"><button id=b style=\"margin:20px;padding:10px 20px\">Go</button><input id=i placeholder=\"name\" style=\"margin:20px\"><div id=d style=\"width:100px;height:60px;background:red;margin:20px\"></div><p>hello</p><script>window.log=[];for (const t of ['click','touchstart','touchend','mousedown','mouseup']) addEventListener(t, e => log.push(t + ':' + (e.target.id||e.target.tagName)));addEventListener('keydown', e => log.push('key:' + e.key));window.strokes=[];for (const t of ['touchstart','touchmove','touchend']) addEventListener(t, e => { if (!window.slow) return; if (t === 'touchmove') { const t0 = performance.now(); while (performance.now() - t0 < 50); } strokes.push([t[5], e.touches[0] ? e.touches[0].clientX : null]); }, { passive: false });</script></body>";

const STATE: &str = "JSON.stringify({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio, ua: navigator.userAgent, tp: navigator.maxTouchPoints, plat: navigator.platform, coarse: matchMedia(\"(pointer:coarse)\").matches, dark: matchMedia(\"(prefers-color-scheme: dark)\").matches })";

const INSETS: &str = "JSON.stringify([\"top\", \"right\", \"bottom\", \"left\"].map((side) => { const d = document.createElement(\"div\"); d.style.cssText = `position:fixed;padding-${side}:env(safe-area-inset-${side})`; document.body.appendChild(d); return getComputedStyle(d)[`padding${side[0].toUpperCase()}${side.slice(1)}`]; }))";

fn png_size(path: &str) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap();
    (u32::from_be_bytes(bytes[16..20].try_into().unwrap()), u32::from_be_bytes(bytes[20..24].try_into().unwrap()))
}

/// The UA names the installed Chromium's major version, which differs between a developer machine and the runner.
fn without_chrome_major(mut state: Value) -> Value {
    if let Some(ua) = state["ua"].as_str() {
        state["ua"] = json!(Regex::new(r"Chrome/\d+\.").unwrap().replace(ua, "Chrome/N.").into_owned());
    }
    state
}

#[test]
fn given_a_button_partly_in_the_rounded_corner_when_a_tap_is_clipped_then_its_visible_center_is_checked() {
    // Given a button whose top-left part is clipped by the iPhone's rounded corner.
    let page = r#"<!doctype html><button data-testid="run" style="position:absolute;left:8px;top:8px;width:32px;height:20px" onclick="window.clicked = true">Run</button>"#;
    let s = browser_session("wf-browser-corner-tap-", &serve_page(page));
    s.open("corner", json!({}));
    s.result(&["open-link", &s.base, "--device", "corner"]);

    // When the first point falls outside the shell's iframe and the center is inside it.
    let tapped = s.rpc("tap", json!({
        "name": "corner", "x": 17.0, "y": 13.0, "selector": "id=run",
        "tapTarget": { "mode": "one", "id": ["^run$", "i"], "tapPoint": { "x": 17.0, "y": 13.0 }, "center": { "x": 24.0, "y": 18.0 } }
    }));

    // Then the actual sent point is the center and reaches the intended button.
    assert_eq!(tapped["screen"], json!({ "x": 24.0, "y": 18.0 }));
    assert_eq!(s.eval_json("corner", "JSON.stringify(window.clicked === true)"), true);
}

#[test]
fn given_a_framed_fixture_when_its_reset_url_is_opened_again_then_the_document_resets() {
    let page = r#"<!doctype html><a data-testid="next" href="?next=1">Next</a><script>window.fixture = 'fresh';</script>"#;
    let s = browser_session("wf-browser-reset-", &serve_page(page));
    s.open("reset", json!({}));
    let reset = || s.result(&["open-link", &s.base, "--device", "reset"]);
    reset();

    s.rpc("outerEval", json!({"name": "reset", "expression": "window.fixture = 'changed'"}));
    reset();
    assert_eq!(s.eval_json("reset", "JSON.stringify(window.fixture)"), "fresh");

    s.result(&["tap-on", "--id", "next", "--device", "reset"]);
    assert_eq!(s.eval_json("reset", "JSON.stringify(location.search)"), "?next=1");
    reset();
    assert_eq!(s.eval_json("reset", "JSON.stringify(location.search)"), "");
}

#[test]
fn given_a_phone_with_no_frame_when_a_page_is_opened_then_the_page_and_its_picture_have_the_phones_own_size_and_safe_areas() {
    // Given an iPhone 16 Pro with nothing drawn around its page
    let s = browser_session("wf-browser-frameless-", &serve_page(PHONE_PAGE));
    let opened = s.result(&["start-device", "--device", "bare", "--screen-size", "iphone-16-pro", "--frame", "none", "--headless"]);

    // When a page is opened and pictured
    s.result(&["open-link", &s.base, "--device", "bare"]);
    let picture = s.root.path().join("bare.png").display().to_string();
    s.result(&["take-screenshot", &picture, "--device", "bare"]);

    // Then both are the phone's 402 by 874 points at three pixels a point, inside its safe areas
    assert_eq!((&opened["renderMode"], &opened["keyboardMode"]), (&json!("plain"), &json!("none")));
    assert_eq!(s.eval_json("bare", "JSON.stringify([innerWidth, innerHeight, devicePixelRatio])"), json!([402, 874, 3]));
    assert_eq!(png_size(&picture), (1206, 2622));
    assert_eq!(s.eval_json("bare", INSETS), json!(["59px", "0px", "34px", "0px"]));
}

#[test]
fn a_phone_framed_session_looks_and_behaves_like_the_device_it_was_opened_as() {
    let s = browser_session("wf-flow-browser-phone-", &serve_page(PHONE_PAGE));

    // When the default device is started and a link opened on it
    let mut opened = s.result(&["start-device", "--device", "a"]);
    let nav = s.result(&["open-link", &s.base, "--device", "a"]);
    // Then the summary and the app frame are an iPhone 15 Pro: viewport, pixel ratio, user agent, touch and safe areas
    opened.as_object_mut().unwrap().remove("systemFont");
    assert_eq!(opened, json!({ "name": "a", "engine": "chromium", "renderMode": "device-frame", "devicePreset": "iphone-15-pro", "orientation": "portrait", "keyboardMode": "mock", "colorScheme": "system", "video": false, "active": true, "targetUrl": null }));
    assert_eq!(nav, json!({ "link": s.base }));
    assert_eq!(s.eval_json("a", STATE), json!({ "w": 393, "h": 852, "dpr": 3, "ua": "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148", "tp": 5, "plat": "iPhone", "coarse": true, "dark": false }));
    assert_eq!(s.eval_json("a", INSETS), json!(["59px", "0px", "34px", "0px"]));

    // When the page is described, and an input takes and loses focus
    let snapshot = s.rpc("snapshot", json!({ "name": "a" }))["yaml"].as_str().unwrap().to_string();
    let keyboard = "JSON.stringify([window.__MCP_KEYBOARD_VISIBLE__, window.__MCP_KEYBOARD_MODE__, window.__MCP_KEYBOARD_HEIGHT__, document.activeElement.id])";
    s.rpc("eval", json!({ "name": "a", "expression": "document.getElementById(\"i\").focus(), \"focused\"" }));
    let shown = waits::wait_until("the app frame is told the keyboard is up", Duration::from_secs(10), || Some(s.eval_json("a", keyboard)).filter(|k| k[0] == true)).unwrap_or_else(|_| s.eval_json("a", keyboard));
    s.rpc("eval", json!({ "name": "a", "expression": "document.getElementById(\"i\").blur(), \"blurred\"" }));
    let down = "JSON.stringify([window.__MCP_KEYBOARD_VISIBLE__, window.__MCP_KEYBOARD_HEIGHT__])";
    let hidden = waits::wait_until("the app frame is told the keyboard is down", Duration::from_secs(10), || Some(s.eval_json("a", down)).filter(|k| k[0] == false)).unwrap_or_else(|_| s.eval_json("a", down));
    // Then the app frame's content is listed with refs, and the app frame is told the mock keyboard's height and mode
    let normal = Regex::new(r"\[ref=f\d+e").unwrap().replace_all(&snapshot, "[ref=e").replace(" [active]", "");
    assert_eq!(normal, ["- generic [ref=e1]:", "  - button \"Go\" [ref=e2]", "  - textbox \"name\" [ref=e3]", "  - paragraph [ref=e5]: hello"].join("\n"));
    assert_eq!((shown, hidden), (json!([true, "overlay", 270, "i"]), json!([false, 0])));

    // When the app is tapped, typed into, keyed, dragged, and a missing element is tapped
    let tap = |r: &str| s.rpc("tap", json!({ "name": "a", "ref": r, "indicator": false }));
    let (tap_button, tap_input) = (tap("#b"), tap("#i"));
    let typed = s.rpc("type", json!({ "name": "a", "ref": "#i", "text": "hello", "indicator": false }));
    let pressed = s.rpc("press", json!({ "name": "a", "key": "Backspace", "repeat": 2 }));
    let dragged = s.rpc("drag", json!({ "name": "a", "ref": "#d", "dx": 30, "dy": 0, "indicator": false }));
    let missing = s.call("tap", json!({ "name": "a", "ref": "#nope", "indicator": false }));
    // Then a phone sees touches then clicks, keys and mouse drags, and the missing ref fails naming it
    for (t, r) in [(&tap_button, "#b"), (&tap_input, "#i")] {
        assert!(t["tapped"] == r && t["pointer"] == "touch" && t["holdMs"].as_f64().unwrap() > 0.0, "{t}");
    }
    assert_eq!((typed["typed"].clone(), pressed, dragged["dragged"].clone()), (json!("#i"), json!({ "key": "Backspace", "repeat": 2 }), json!("#d")));
    assert_eq!(
        s.eval_json("a", "JSON.stringify([window.log, document.getElementById(\"i\").value])"),
        json!([["touchstart:b", "touchend:b", "mousedown:b", "mouseup:b", "click:b", "touchstart:i", "touchend:i", "mousedown:i", "mouseup:i", "click:i", "key:Backspace", "key:Backspace", "mousedown:d", "mouseup:d", "click:d"], "hel"])
    );
    assert!(missing.as_ref().unwrap_err().contains("tap: no element resolved for ref \"#nope\""), "{missing:?}");

    // When a human stroke 300 px long is drawn while the page spends 50 ms on every touch move
    s.rpc("eval", json!({ "name": "a", "expression": "window.slow = true, \"slow\"" }));
    let stroke = s.rpc("stroke", json!({ "name": "a", "ref": "#d", "units": "px", "points": [{ "x": 0, "y": 30 }, { "x": 300, "y": 30 }], "human": true, "indicator": false }));
    let felt = s.eval_json("a", "JSON.stringify(window.strokes)");
    // Then the finger keeps a hand's pace (its planned 0.73 s, not 50 ms a sample) by sending only the latest of the moves
    // already due, as a touchscreen coalesces them: one touch down at the path's start, its last point, one lift; the result
    // counts the moves sent (the page may coalesce more itself) and coalesced, and the 50 ms each move blocked
    let (samples, ms) = (stroke["samples"].as_u64().unwrap(), stroke["ms"].as_u64().unwrap());
    let felt = felt.as_array().unwrap();
    let kinds: String = felt.iter().map(|e| e[0].as_str().unwrap()).collect();
    assert!(stroke["pointer"] == "touch" && samples == 44 && (700..1400).contains(&ms), "{stroke}");
    let (sent, coalesced) = (stroke["sent"].as_u64().unwrap(), stroke["coalesced"].as_u64().unwrap());
    assert!(kinds.matches('m').count() <= sent as usize && coalesced > 0 && sent + coalesced == samples - 1 && stroke["maxMoveMs"].as_u64() >= Some(50), "{stroke} {kinds}");
    assert!(kinds.starts_with("sm") && kinds.ends_with("me") && kinds.matches('s').count() == 1 && kinds.matches('e').count() == 1 && kinds.len() < samples as usize + 1, "{felt:?}");
    let x = |e: &Value| e[1].as_f64().unwrap();
    assert!((x(&felt[0]) - 20.0).abs() <= 1.0 && (x(&felt[felt.len() - 2]) - 320.0).abs() <= 1.0, "{felt:?}");

    // When the indicator commands are called through the daemon (no CLI verb: scripts that dispatch their own events use them)
    let markers = || s.eval_json("a", "JSON.stringify(document.querySelectorAll(\"[data-testid=wf-browser-tap-indicator]\").length)").as_i64().unwrap();
    let before = markers();
    let hidden_tap = s.call("indicateAppTap", json!({ "name": "a", "x": 40, "y": 60, "indicator": false }));
    let after_hidden = markers();
    let shown_tap = s.call("indicateAppTap", json!({ "name": "a", "x": 40, "y": 60 }));
    let key = s.call("indicateKeyPress", json!({ "name": "a", "char": "q" }));
    let no_char = s.call("indicateKeyPress", json!({ "name": "a" }));
    // Then a tap marker lands in the app frame only when indicators are on, and a key indicator needs its char
    assert_eq!((before, hidden_tap.is_ok(), after_hidden, shown_tap.is_ok(), markers()), (0, true, 0, true, 1));
    assert_eq!((key.is_ok(), no_char), (true, Err("indicateKeyPress needs char".to_string())));
    // and the markers' script is installed in the frame once, so a later marker sends only its call
    assert_eq!(s.eval_json("a", "JSON.stringify(typeof window.__wfMarks)"), json!("object"));

    // When a landscape Pixel 8 with a dark scheme is opened beside it, and screenshotted
    let pixel = s.open("p", json!({ "devicePreset": "pixel-8", "orientation": "landscape", "colorScheme": "dark" }));
    s.rpc("navigate", json!({ "name": "p", "url": s.base }));
    let shot = s.rpc("screenshot", json!({ "name": "p" }));
    // Then its app frame is rotated, Android-identified and dark, and the PNG is the fitted shell at the device pixel ratio
    assert_eq!([pixel["devicePreset"].as_str(), pixel["orientation"].as_str(), pixel["colorScheme"].as_str()], [Some("pixel-8"), Some("landscape"), Some("dark")]);
    assert_eq!(without_chrome_major(s.eval_json("p", STATE)), json!({ "w": 915, "h": 412, "dpr": 2.625, "ua": "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/AP2A.240805.005; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/N.0.0.0 Mobile Safari/537.36", "tp": 5, "plat": "Linux armv81", "coarse": true, "dark": true }));
    assert_eq!(s.eval_json("p", INSETS), json!(["0px", "24px", "0px", "16px"]));
    assert_eq!(png_size(shot["path"].as_str().unwrap()), (2468, 1250));

    // When a screen size that does not exist is asked for, and a device is stopped and started again
    let unknown = s.wf(&["start-device", "--device", "x", "--screen-size", "nokia-3310"]);
    let close = s.result(&["stop-device", "--device", "p"]);
    let list = s.result(&["list-devices"]);
    let again = s.wf(&["start-device", "--device", "p"]);
    // Then the unknown size is named with the known ones, the stopped device is gone and its name free again
    assert_eq!(unknown.exit_code, 2);
    assert!(line(&unknown)["error"].as_str().unwrap().contains("unknown screen size 'nokia-3310': one of iphone-se"), "{}", unknown.stdout);
    assert_eq!(close, json!({ "closed": ["p"] }));
    assert!(!list["devices"].to_string().contains("\"p\"") && list["daemon"]["running"] == true, "{list}");
    assert_eq!(again.exit_code, 0, "{}", again.stdout);

    // When a browser is started with launch flags and an environment through the daemon
    let launched = s.call("open", json!({ "name": "l", "renderMode": "plain", "keyboardMode": "none", "headless": true, "launchArgs": ["--force-prefers-reduced-motion"], "launchEnv": { "TZ": "Asia/Tokyo" }, "markers": false }));
    s.rpc("navigate", json!({ "name": "l", "url": s.base }));
    // Then the page sees the flag and the environment
    assert!(launched.is_ok(), "{launched:?}");
    assert_eq!(s.eval_json("l", "JSON.stringify({ reduced: matchMedia(\"(prefers-reduced-motion: reduce)\").matches, tz: Intl.DateTimeFormat().resolvedOptions().timeZone })"), json!({ "reduced": true, "tz": "Asia/Tokyo" }));

    // When the button is tapped there, opened without markers, and in a plain session that has them
    s.call("open", json!({ "name": "m", "renderMode": "plain", "keyboardMode": "none", "headless": true })).unwrap();
    s.rpc("navigate", json!({ "name": "m", "url": s.base }));
    let marked = |name: &str| {
        s.rpc("eval", json!({ "name": name, "expression": "window.marked = false, new MutationObserver(() => { window.marked ||= !!document.querySelector(\"[data-testid=wf-browser-tap-indicator]\") }).observe(document, { childList: true, subtree: true }), \"watching\"" }));
        s.rpc("tap", json!({ "name": name, "ref": "#b" }));
        s.eval_json(name, "JSON.stringify(window.marked)")
    };
    // Then only the session with markers drew one
    assert_eq!((marked("l"), marked("m")), (json!(false), json!(true)));
}
