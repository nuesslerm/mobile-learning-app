use crate::browser_support::{browser_session, parse, serve_page};
use serde_json::{json, Value};
use std::time::Duration;

const FINDER_PAGE: &str = "<!doctype html><title>finder</title><meta name=viewport content=\"width=device-width,initial-scale=1\"><body style=\"margin:0;font:16px sans-serif\">\
<div style=\"overflow:hidden;width:120px;height:60px;position:relative\"><button data-testid=\"Clipped\" onclick=\"log.push('clip')\" style=\"position:absolute;left:80px;top:0;width:100px;height:40px\">Clip</button></div>\
<p style=\"display:none\">Hello world</p><p data-testid=\"Hello\">Hello world</p>\
<input data-testid=\"Name\" value=\"Ada\" style=\"width:200px\">\
<button data-testid=\"Warn\" onclick=\"console.warn('clicked %s', 'it'); setTimeout(() => { const b = document.createElement('button'); b.dataset.testid = 'Late'; b.textContent = 'Late'; b.style.cssText = 'position:fixed;right:0;top:100px'; document.body.append(b); }, 300)\">Warn</button>\
<iframe data-testid=\"CodeEditorInput\" style=\"width:300px;height:80px;border:0\" srcdoc=\"<div class=cm-content><div class=cm-line>line one</div><div class=cm-line>line two</div></div>\"></iframe>\
<div data-testid=\"A\"><div data-testid=\"B\"><span data-testid=\"C\">c</span></div><div data-testid=\"D\">d</div></div><div data-testid=\"Plain\" style=\"width:40px;height:10px\"></div>\
<div data-testid=\"Row\" style=\"position:fixed;left:0;top:400px;width:300px;height:40px;overflow-x:auto;white-space:nowrap\"><span style=\"display:inline-block;width:500px\">row</span><button data-testid=\"End\">End</button></div>\
<button data-testid=\"Spawn\" style=\"position:fixed;right:0;top:160px\" onclick=\"const s = document.createElement('button'); s.dataset.testid = 'Slider'; s.textContent = 'S'; s.style.cssText = 'position:fixed;left:0;top:300px;width:30px;height:30px;padding:0'; s.onclick = () => log.push('slider@' + parseInt(s.style.left)); document.body.append(s); let n = 0; const t = setInterval(() => { n += 1; s.style.left = n * 40 + 'px'; if (n === 8) clearInterval(t); }, 60)\">Spawn</button>\
<button data-testid=\"Delay\" style=\"position:fixed;right:0;top:220px\" onclick=\"setTimeout(() => { const p = document.createElement('p'); p.dataset.testid = 'Delayed'; p.textContent = 'Delayed'; p.style.cssText = 'position:fixed;left:0;top:250px;margin:0'; document.body.append(p); }, 800)\">Delay</button>\
<div style=\"height:2000px\"></div><button data-testid=\"Below\">Below</button>\
<script>window.log = []; console.info('loaded'); console.warn('while loading');</script></body>";

#[test]
fn given_a_covered_control_when_tapped_by_selector_then_no_input_reaches_the_overlay() {
    // Given a framed device with an overlay covering a button and its label.
    let page = r#"<!doctype html><meta name="viewport" content="width=device-width, initial-scale=1">
<button id="run" data-testid="run" style="position:absolute;left:20px;top:20px;width:100px;height:70px"><span data-testid="run-label">Run</span></button>
<button id="overlay" data-testid="overlay" style="position:absolute;left:10px;top:10px;width:120px;height:90px">Overlay</button>
<script>window.hits = []; for (const el of document.querySelectorAll('button')) el.onclick = () => hits.push(el.id);</script>"#;
    let s = browser_session("wf-browser-tap-target-", &serve_page(page));
    s.open("tap-target", json!({}));
    s.result(&["open-link", &s.base, "--device", "tap-target"]);
    let tap = |args: &[&str]| {
        let mut command = vec!["tap-on", "--device", "tap-target"];
        command.extend_from_slice(args);
        s.wf(&command)
    };
    let hits = || s.eval_json("tap-target", "JSON.stringify(hits)");

    // When a selector points through the overlay, then neither control receives the tap.
    let refused = tap(&["--id", "run"]);
    assert_eq!(refused.exit_code, 1, "{}{}", refused.stdout, refused.stderr);
    assert!(parse(&refused.stdout)["error"].as_str().unwrap().contains("overlay"), "{}", refused.stdout);
    assert_eq!(hits(), json!([]));

    // When the caller explicitly taps the point, then the overlay receives it.
    let point = tap(&["--point", "40,40"]);
    assert_eq!(point.exit_code, 0, "{}{}", point.stdout, point.stderr);
    assert_eq!(hits(), json!(["overlay"]));

    // When the preferred point is covered but some of the button remains visible.
    s.rpc("outerEval", json!({ "name": "tap-target", "expression": "document.getElementById('overlay').style.width = '27px'" }));
    s.rpc("tap", json!({
        "name": "tap-target", "selector": "id=run", "x": 28.0, "y": 45.0,
        "tapTarget": {"mode": "one", "id": ["^run$", "i"], "center": {"x": 70.0, "y": 55.0}}
    }));
    assert_eq!(hits(), json!(["overlay", "run"]));

    // When the overlay is removed, then both the button and its nested label activate the button.
    s.rpc("outerEval", json!({ "name": "tap-target", "expression": "document.getElementById('overlay').remove()" }));
    for target in ["run", "run-label"] {
        let tapped = tap(&["--id", target]);
        assert_eq!(tapped.exit_code, 0, "{}{}", tapped.stdout, tapped.stderr);
    }
    assert_eq!(hits(), json!(["overlay", "run", "run", "run"]));

    let measure = |check: bool| {
        let mut args = json!({ "name": "tap-target", "x": 40.0, "y": 40.0, "mouse": true });
        if check {
            args["selector"] = json!("id=run");
            args["tapTarget"] = json!({ "mode": "one", "id": ["^run$", "i"], "tapPoint": { "x": 40.0, "y": 40.0 } });
        }
        let started = std::time::Instant::now();
        s.rpc("tap", args);
        started.elapsed().as_millis()
    };
    let timings: Vec<_> = (0..3).map(|_| (measure(false), measure(true))).collect();
    eprintln!("framed mouse tap fixture (unchecked, checked ms): {timings:?}");
    s.rpc("outerEval", json!({ "name": "tap-target", "expression": "hits.length = 0" }));

    // A shell overlay can also intercept the transformed point before it reaches the app frame.
    s.rpc("shellEval", json!({ "name": "tap-target", "expression": "const overlay = document.createElement('div'); overlay.id = 'shell-blocker'; overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483647'; document.body.append(overlay)" }));
    let refused = tap(&["--id", "run"]);
    assert_eq!(refused.exit_code, 1, "{}{}", refused.stdout, refused.stderr);
    assert!(parse(&refused.stdout)["error"].as_str().unwrap().contains("shell-blocker"), "{}", refused.stdout);
    assert_eq!(hits(), json!([]));
}

#[test]
fn typing_follows_the_focused_field_outside_an_editable_iframe() {
    // Given a review field beside an editor that has its own frame
    let page = r#"<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1">
        <textarea data-testid="ReviewText" style="display:block;width:250px;height:60px"></textarea>
        <iframe title="Background editor" srcdoc="<textarea aria-label='Background editor'>unchanged</textarea>"></iframe>"#;
    let s = browser_session("wf-browser-caret-frame-", &serve_page(page));
    s.wf(&["start-device", "--device", "t", "--headless"]);
    s.wf(&["open-link", &s.base, "--device", "t"]);

    // When the user taps the review field and types
    s.wf(&["tap-on", "--id", "ReviewText", "--device", "t"]);
    let typed = s.wf(&["input-text", "review", "--device", "t"]);

    // Then only the field that received the tap gets the text
    assert_eq!(typed.exit_code, 0, "{}{}", typed.stdout, typed.stderr);
    let values = s.rpc("outerEval", json!({
        "name": "t",
        "expression": "[document.querySelector('textarea').value, document.querySelector('iframe').contentDocument.querySelector('textarea').value]"
    }));
    assert_eq!(parse(values["result"].as_str().unwrap()), json!(["review", "unchanged"]));
}

#[test]
fn the_device_verbs_find_clip_tap_and_read_a_framed_page_without_writing_to_it() {
    let s = browser_session("wf-flow-browser-finder-", &serve_page(FINDER_PAGE));
    s.wf(&["start-device", "--device", "t"]);
    s.wf(&["open-link", &s.base, "--device", "t"]);
    let verb = |args: &[&str]| {
        let r = s.wf(args);
        let v: Value = serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("{args:?}: {e}: {}{}", r.stdout, r.stderr));
        (r.exit_code, v)
    };
    let result = |args: &[&str]| {
        let (code, v) = verb(args);
        assert_eq!(code, 0, "{args:?}: {v}");
        v["result"].clone()
    };
    let app = |expr: &str| -> Value { serde_json::from_str(parse(s.rpc("outerEval", json!({ "name": "t", "expression": expr }))["result"].as_str().unwrap()).as_str().unwrap()).unwrap() };

    // When a test's session is opened beside the hand-opened one, and elements are looked up with no --device
    let opened = s.rpc("open", json!({ "name": "owned", "renderMode": "plain", "headless": true, "owner": std::process::id() }));
    let clip = result(&["get-element", "--id", "Clipped"]);
    let hello = result(&["get-element", "hello WORLD"]);
    let name = result(&["get-element", "--id", "Name"]);
    let editor = result(&["get-element", "--id", "CodeEditorInput"]);
    let below = result(&["get-element", "--id", "Below"]);
    let nested = result(&["get-element", "--id", "[A-D]"]);
    let plain = result(&["get-element", "--id", "Plain"]);
    let buffer_matched = result(&["get-element", "--id", "CodeEditorInput", "--text", ".*line one.*"]);
    let line = result(&["get-element", "line one"]);
    // Then the owned session is left out, the clipped button is only its on-screen part, text matches whole and ignoring case
    // on the visible copy, an input reads as its value, the editor's web view as its lines, and an element below the fold is nil
    assert_eq!(opened["owner"], json!(std::process::id()), "{opened}");
    assert_eq!(clip, json!({ "bounds": { "left": 80, "top": 0, "right": 120, "bottom": 40, "cx": 100, "cy": 20 }, "text": "Clip" }));
    assert_eq!((hello["text"].clone(), hello["bounds"]["top"].as_i64().is_some_and(|t| t >= 60)), (json!("Hello world"), true), "{hello}");
    assert_eq!(name["text"], "Ada");
    assert_eq!(editor["text"], "line one\nline two");
    assert_eq!(below, Value::Null);
    // and of nested matches the first with no match inside it wins, an element with no text or label reads as null, and the
    // editor's buffer is its text but never matched, while a line of it matches inside the web view
    assert_eq!(nested["text"], "c", "{nested}");
    assert_eq!(plain["text"], Value::Null, "{plain}");
    assert_eq!(buffer_matched, Value::Null);
    assert_eq!(line["text"], "line one");
    assert!(app("JSON.stringify(document.querySelectorAll('[data-wf-text-target]').length)") == json!(0));

    // When a condition met at its third check is waited for, checked every 400 ms, on a page that does not change (its
    // documents already watched by a wait before it), and one met at its fourth, checked every 1000 ms, while the page
    // changes every 5 ms
    let third = ["extended-wait-until", "--condition", "(function() k = (k or 0) + 1; return k >= 3 and k end)()", "--interval", "400", "--timeout", "5000"];
    result(&third);
    let still = result(&third);
    app("JSON.stringify(window.churn = setInterval(() => { document.body.dataset.tick = String(Date.now()); }, 5))");
    let busy = result(&["extended-wait-until", "--condition", "(function() k = (k or 0) + 1; return k >= 4 and k end)()", "--interval", "1000", "--timeout", "5000"]);
    app("JSON.stringify(clearInterval(window.churn) || 0)");
    // Then with nothing changing each pause runs its whole interval, and while the page changes all the time a check still
    // comes at least 50 ms after the last (the interval's minimum), never back to back, yet long before the interval
    assert!(still["value"].as_f64() == Some(3.0) && still["ms"].as_u64().is_some_and(|ms| ms >= 790), "{still}");
    assert!(busy["value"].as_f64() == Some(4.0) && busy["ms"].as_u64().is_some_and(|ms| (150..2000).contains(&ms)), "{busy}");

    // When the clipped button is tapped, the field is typed into before and after it is tapped, and a button logs and adds one
    let tap = result(&["tap-on", "--id", "Clipped", "--device", "t"]);
    let (refused, why) = verb(&["input-text", "x"]);
    let keyboard_down = result(&["get-device-state", "keyboard"]);
    result(&["tap-on", "--id", "Name"]);
    // the tap raises the keyboard asynchronously, so a loaded runner may read it before it is up
    let keyboard_up = waits::wait_until("the keyboard is up", Duration::from_secs(5), || Some(result(&["get-device-state", "keyboard"])).filter(|k| k["visible"] == true)).unwrap_or_else(|_| result(&["get-device-state", "keyboard"]));
    result(&["input-text", "Q"]);
    result(&["tap-on", "--text", "warn"]);
    let late = result(&["extended-wait-until", "--visible", "--id", "Late", "--timeout", "5000"]);
    let gone = result(&["extended-wait-until", "--not-visible", "--id", "Below", "--timeout", "0"]);
    // Then the tap lands inside the visible part, typing waits for the keyboard the tap raised, the wait meets the late button,
    // and the console holds the page's lines from its load on, at their levels, without the device frame's own
    let (x, y) = (tap["x"].as_f64().unwrap(), tap["y"].as_f64().unwrap());
    assert!((88.0..=112.0).contains(&x) && (8.0..=32.0).contains(&y), "{tap}");
    assert_eq!(app("JSON.stringify(window.log)"), json!(["clip"]));
    assert!(refused == 1 && why["error"].as_str().unwrap().contains("the keyboard is down -- tap the field first"), "{why}");
    assert_eq!(keyboard_down, json!({ "visible": false, "bounds": null }));
    assert!(keyboard_up["visible"] == true && keyboard_up["bounds"]["bottom"].as_i64().unwrap() - keyboard_up["bounds"]["top"].as_i64().unwrap() == 270, "{keyboard_up}");
    assert!(app("JSON.stringify(document.querySelector('[data-testid=Name]').value)").as_str().unwrap().contains('Q'));
    assert!(late["met"] == true && late["value"]["text"] == "Late", "{late}");
    assert_eq!((gone["met"].clone(), gone["value"].clone()), (json!(true), json!(true)));
    let warn = result(&["get-logs"]);
    let info = result(&["get-logs", "--level", "info"]);
    assert_eq!(warn, json!(["warn: while loading", "warn: clicked it (at onclick)"]), "{warn}");
    assert!(info.as_array().unwrap().iter().any(|l| l == "info: loaded"), "{info}");
    assert_eq!(result(&["clear-logs"])["cleared"].as_u64().map(|n| n >= 2), Some(true));
    assert_eq!(result(&["get-logs", "--level", "debug"]), json!([]));

    // Given a cleared console, when two identical messages arrive after a read, then both are returned once.
    let baseline = result(&["get-logs-since", "0"]);
    let cursor = baseline["cursor"].as_u64().unwrap().to_string();
    app("JSON.stringify((console.info('repeated'), console.info('repeated'), true))");
    let page = result(&["get-logs-since", &cursor]);
    let lines = page["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{page}");
    assert!(lines.iter().all(|line| line.as_str().unwrap().starts_with("info: repeated")), "{page}");
    assert_eq!(page["dropped"], 0);
    assert_eq!(result(&["get-logs-since", &page["cursor"].as_u64().unwrap().to_string()])["lines"], json!([]));
    assert_eq!(result(&["get-logs", "--level", "info"]), page["lines"]);

    // When the end of a row that scrolls sideways, 400 px down the screen, is scrolled into view by touch
    let (scrolled, end) = verb(&["scroll-until-visible", "--element-id", "End", "--from-id", "Row", "--direction", "RIGHT", "--device", "t"]);
    // Then the drag moved the row: the window covers the emulated screen (a headless one is 500x180, and a drag below it moved
    // nothing)
    assert!(scrolled == 0 && end["result"]["swipes"].as_u64().is_some_and(|n| n >= 1) && end["result"]["text"] == "End", "{end}");

    // When a button is tapped that slides in a second one (40 px every 60 ms, wider than it, for 480 ms), and the second is
    // tapped at once
    result(&["tap-on", "--id", "Spawn"]);
    result(&["tap-on", "--id", "Slider"]);
    // Then the tap waits in the page until two looks 100 ms apart agree on its box, and lands on it where it stopped
    assert_eq!(app("JSON.stringify(window.log.filter((l) => l.startsWith('slider')))"), json!(["slider@320"]));

    // When a button is tapped that adds an element 800 ms later, and a condition checked every 3 s waits for it
    result(&["tap-on", "--id", "Delay"]);
    let soon = result(&["extended-wait-until", "--condition", "device:get_element({id='Delayed'}) ~= nil", "--interval", "3000", "--timeout", "8000"]);
    // Then the page's change wakes the next check: it is met long before the 3 s a sleep between checks would take, with a
    // check per change (the tap markers fading, the element added), not a busy poll
    assert!(soon["met"] == true && soon["checks"].as_u64().is_some_and(|n| (2..=8).contains(&n)) && soon["ms"].as_u64().is_some_and(|ms| ms < 2000), "{soon}");

    // When a test's script reads an element below the fold, a clipped one, the editor buffer and the logs
    let lua = s.repo.join("below.lua");
    std::fs::write(&lua, format!("device:open_link('{}')\nlocal clip = device:get_element({{id='Clipped'}})\nlog(json.encode({{ seen = device:get_element({{id='Below'}}) ~= nil, clip = clip.bounds.right, editor = device:get_element({{id='CodeEditorInput'}}).text, logs = device:get_logs() }}))", s.base)).unwrap();
    let run = s.wf(&["test", &lua.display().to_string(), "--no-record"]);
    // Then get_element sees only what is on screen, with its on-screen part, and get_logs holds the warning logged while the
    // page loaded
    let line = run.stdout.lines().find(|l| l.starts_with('{')).unwrap_or_else(|| panic!("{}{}", run.stdout, run.stderr));
    let below: Value = serde_json::from_str(line).unwrap();
    assert_eq!((below["seen"].clone(), below["editor"].clone(), below["logs"].clone()), (json!(false), json!("line one\nline two"), json!(["warn: while loading"])), "{below}");
    assert!(below["clip"].as_i64().is_some_and(|r| r < 180), "the clipped element's bounds are its on-screen part: {below}");

    // When a run is stopped while a selector wait still has a minute to go
    let stop = s.repo.join("stop.lua");
    // (timed from the signal: on a loaded host the browser's start and open_link alone can take longer than the bound)
    let signalled = s.repo.join("stop.signalled");
    std::fs::write(&stop, format!("device:open_link('{}')\nos.execute('(sleep 2; touch {}; kill -TERM $PPID) &')\ndevice:extended_wait_until{{visible={{id='Never'}}, timeout=60000}}\nlog('never')", s.base, signalled.display())).unwrap();
    let stopped = s.wf(&["test", &stop.display().to_string(), "--no-record"]);
    let after_signal = std::fs::metadata(&signalled).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    // Then the wait ends within a slice of the stop, with the stop's reason, instead of waiting out its timeout
    assert!(stopped.exit_code == 124 && after_signal.is_some_and(|d| d.as_secs() < 10) && stopped.stderr.contains("stopped: SIGTERM received") && !stopped.stdout.contains("never"), "{after_signal:?} after the signal: {}{}", stopped.stdout, stopped.stderr);

    // When a wait runs out
    let missed = s.wf_env(&["extended-wait-until", "--visible", "--id", "Nope", "--timeout", "200"], &[("WF_WAIT_DIAGNOSE_MS", "100")]);
    let failure: Value = serde_json::from_str(missed.stdout.trim()).unwrap_or_else(|e| panic!("{e}: {}", missed.stdout));
    // Then its evidence holds the page's hierarchy: the elements on screen with their ids and texts
    let hierarchy: Value = serde_json::from_str(&std::fs::read_to_string(failure["evidence"]["hierarchy"].as_str().unwrap()).unwrap()).unwrap();
    assert!(missed.exit_code == 1 && hierarchy["elements"].as_array().unwrap().iter().any(|e| e["id"] == "Clipped" && e["text"] == "Clip"), "{failure} {hierarchy}");

    // When the screen state and a pixel are read
    let screen = result(&["get-device-state", "screen"]);
    let shot = s.repo.join("shot.png").display().to_string();
    let saved = result(&["take-screenshot", &shot]);
    // Then the screen is the preset's, and the screenshot is it at the pixel ratio
    assert_eq!(screen, json!({ "width": 393, "height": 852, "dpr": 3 }));
    assert!(saved["width"].as_u64().unwrap() >= 393 * 3, "{saved}");
}
