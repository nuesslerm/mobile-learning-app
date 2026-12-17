use crate::browser_support::{parse, line, browser_session};
use serde_json::{json, Value};
use std::time::Duration;

const OBSERVED_SCRIPT: &str = "function used() { return 1 + 1; }\nfunction neverCalled() { return 'x'.repeat(200) + 'unused padding to make the script clearly larger than what runs'; }\nwindow.usedResult = used();\n";

const DEBUG_SERVER: &str = r#"
const http = require('node:http');
const map = { version: 3, file: 'app.js', sources: ['src/math.ts'], names: [], mappings: 'AAAA;AACA;AACA;AACA;AACA' };
const loopMap = { version: 3, file: 'loop.js', sources: ['src/loop.ts'], names: [], mappings: 'AAAA;AACA;AACA;AACA;AACA;AACA' };
const files = {
  '/page.html': ['text/html', '<!doctype html><title>dbg</title><body><button id="go" style="width:200px;height:80px" onclick="window.run()">go</button><script src="/app.js"></script></body>'],
  '/loop.html': ['text/html', '<!doctype html><title>loop</title><body><script src="/loop.js"></script></body>'],
  '/loop.js': ['text/javascript', 'var ticks = 0;\nfunction tick() {\n  var next = ticks + 1;\n  ticks = next;\n}\nsetInterval(tick, 1000);\n//# sourceMappingURL=/loop.js.map'],
  '/loop.js.map': ['application/json', JSON.stringify(loopMap)],
  '/app.js': ['text/javascript', 'function add(a, b) {\n  var sum = a + b;\n  return sum;\n}\nwindow.run = function () { return add(2, 3); };\n//# sourceMappingURL=/app.js.map'],
  '/app.js.map': ['application/json', JSON.stringify(map)],
};
const s = http.createServer((q, r) => { const f = files[q.url.split('?')[0]]; if (!f) { r.writeHead(404); r.end(); return; } r.writeHead(200, { 'content-type': f[0] }); r.end(f[1]); });
s.listen(0, '127.0.0.1', () => console.log(s.address().port));
"#;

#[test]
fn a_phone_framed_session_measures_memory_and_coverage_for_a_benchmark() {
    let server = format!(
        "const http = require('node:http'); const js = {}; const page = {}; const s = http.createServer((q, r) => {{ if (q.url === '/s.js') {{ r.writeHead(200, {{ 'content-type': 'text/javascript' }}); setTimeout(() => r.end(js), 400); }} else {{ r.writeHead(200, {{ 'content-type': 'text/html' }}); r.end(page); }} }}); s.listen(0, '127.0.0.1', () => console.log(s.address().port));",
        json!(OBSERVED_SCRIPT),
        json!("<!doctype html><title>app</title><body><div id=root></div><script src=\"/s.js\"></script></body>")
    );
    let s = browser_session("wf-flow-browser-observe-", &server);
    let memory = |extra: Value| {
        let mut args = json!({ "name": "a" });
        for (k, v) in extra.as_object().into_iter().flatten() {
            args[k] = v.clone();
        }
        s.rpc("memory", args)
    };

    // When coverage starts before the first navigation, and stops after it; and stopping a session that never started it
    // (wf bench calls these RPC methods, which lost their CLI verbs)
    s.open("a", json!({}));
    let out = s.root.path().join("cov/ranges.json");
    let started = s.rpc("coverage", json!({ "name": "a", "action": "start" }));
    s.rpc("navigate", json!({ "name": "a", "url": s.base }));
    let stopped = s.rpc("coverage", json!({ "name": "a", "action": "stop", "out": out.display().to_string() }));
    s.open("b", json!({}));
    let never = s.call("coverage", json!({ "name": "b", "action": "stop" }));
    // Then the page script reports what ran, its ranges are written, and the other fails saying coverage was not started
    assert_eq!(started, json!({ "started": true }));
    let scripts = stopped["scripts"].as_array().unwrap();
    let script = scripts.iter().find(|x| x["url"].as_str().unwrap().ends_with("/s.js")).expect("the page script");
    assert_eq!(script["length"].as_u64(), Some(OBSERVED_SCRIPT.len() as u64));
    assert!(script["executedBytes"].as_u64().unwrap() > 0 && script["executedBytes"].as_u64().unwrap() < OBSERVED_SCRIPT.len() as u64);
    let file = parse(&std::fs::read_to_string(&out).unwrap());
    let ranges = file["scripts"].as_array().unwrap().iter().find(|x| x["url"].as_str().unwrap().ends_with("/s.js")).unwrap()["ranges"].as_array().unwrap().clone();
    assert!(!ranges.is_empty() && ranges.iter().all(|r| r[1].as_u64().unwrap() <= OBSERVED_SCRIPT.len() as u64 && r[0].as_u64().unwrap() < r[1].as_u64().unwrap()));
    assert!(never.as_ref().unwrap_err().contains("coverage was not started on this browser"), "{never:?}");
    // and navigate returned only after the app ran its script
    assert_eq!(s.rpc("eval", json!({ "name": "a", "expression": "window.usedResult" }))["result"], json!("2"));

    // When memory is sampled with a forced GC, after adding 600 nodes and 50 listeners, and with a heap snapshot
    let first = memory(json!({ "label": "first", "gc": true }));
    let before = first["targets"][0].clone();
    s.rpc("eval", json!({ "name": "a", "expression": "(() => { const root = document.getElementById('root'); for (let i = 0; i < 600; i++) { const d = document.createElement('div'); if (i < 50) d.addEventListener('click', () => {}); root.appendChild(d); } return 'ok'; })()" }));
    let after = memory(json!({ "gc": true }))["targets"][0].clone();
    let path = s.root.path().join("heap/a.heapsnapshot");
    let snapshot = memory(json!({ "snapshot": path.display().to_string() }));
    // Then the sample has the benchmark fields, the next one shows the nodes and listeners, and the snapshot is written and sized
    assert_eq!((first["label"].as_str(), first["gc"].clone(), first["scope"].as_str()), (Some("first"), json!(true), Some("lab-only")));
    assert!(first["at"].is_number());
    let mut keys: Vec<&String> = before.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["documents", "domNodes", "frames", "jsHeapTotalBytes", "jsHeapUsedBytes", "layoutObjects", "listeners", "target"]);
    assert!(before["jsHeapUsedBytes"].as_f64().unwrap() > 100_000.0 && before["domNodes"].as_f64().unwrap() > 10.0);
    assert!(after["domNodes"].as_f64().unwrap() - before["domNodes"].as_f64().unwrap() >= 600.0);
    assert!(after["listeners"].as_f64().unwrap() - before["listeners"].as_f64().unwrap() >= 50.0);
    assert_eq!((snapshot["snapshot"]["path"].as_str(), snapshot["snapshot"]["bytes"].as_u64()), (Some(path.to_str().unwrap()), Some(std::fs::metadata(&path).unwrap().len())));
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("{\"snapshot\""));
}

#[test]
fn an_agent_debugs_a_page_by_its_source_mapped_lines_without_touching_the_code() {
    let s = browser_session("wf-flow-browser-debug-", DEBUG_SERVER);
    let out = |args: &[&str]| {
        let o = s.wf(args);
        assert_eq!(o.exit_code, 0, "{args:?}: {}{}", o.stdout, o.stderr);
        line(&o)["result"].clone()
    };

    // Given a recorded page whose bundle maps to src/math.ts
    let video = s.root.path().join("v.mp4").display().to_string();
    s.open("a", json!({ "video": true, "videoPath": video }));
    s.rpc("navigate", json!({ "name": "a", "url": s.base }));

    // When an unknown file is asked for, then a logpoint on `return sum;` with two captures, and the page calls the function
    // (a logpoint is armed by the test, `test --logpoint`, over the daemon's debugSet)
    let unknown = s.call("debugSet", json!({ "name": "a", "file": "src/nope.ts", "line": 1 }));
    let set = s.rpc("debugSet", json!({ "name": "a", "file": "src/math.ts", "line": 3, "capture": "sum,a + b" }));
    let returned = s.eval_json("a", "JSON.stringify(window.run())");
    let hits = s.rpc("debugHits", json!({ "name": "a" }))["hits"].as_array().cloned().unwrap();
    // Then the unknown file names the files the page has maps for, the point resolves, the page is not held up, and one record
    // carries the stack at the original line, the locals and the captures, with no input action before it
    let unknown = unknown.unwrap_err();
    assert!(unknown.contains("src/math.ts") && unknown.contains("src/nope.ts"), "{unknown}");
    assert_eq!(set["resolved"], json!(true), "{set}");
    assert_eq!((returned, hits.len()), (json!(5), 1));
    let hit = &hits[0];
    assert_eq!((hit["file"].clone(), hit["line"].clone(), hit["function"].clone(), hit["frames"][0]["function"].clone(), hit["frames"][0]["file"].clone()), (json!("src/math.ts"), json!(3), json!("add"), json!("add"), json!("src/math.ts")));
    assert_eq!((hit["captures"]["sum"].clone(), hit["captures"]["a + b"].clone(), hit["locals"]["a"].clone(), hit["locals"]["b"].clone()), (json!(5), json!(5), json!(2), json!(3)));
    assert_eq!((hit["source"].clone(), hit["action"].clone()), (json!({ "file": "src/math.ts", "line": 3, "column": 1, "mapped": true }), json!(null)));
    assert!(hit["at_ms"].as_u64().is_some(), "{hit}");

    // When the button is tapped twice, and the recording stopped (a line is written once the video holds its frame)
    for _ in 0..2 {
        s.rpc("tap", json!({ "name": "a", "ref": "#go" }));
    }
    s.rpc("recordStop", json!({ "name": "a" }));
    // Then each new hit names the tap that caused it, as the input log beside the video does
    let actions: Vec<Value> = s.rpc("debugHits", json!({ "name": "a" }))["hits"].as_array().unwrap().iter().skip(1).map(|h| h["action"].clone()).collect();
    assert_eq!(actions, [json!(1), json!(2)]);
    let logged: Vec<Value> = std::fs::read_to_string(s.root.path().join("v.inputs.jsonl")).unwrap().lines().map(|l| parse(l)["action"].clone()).collect();
    assert_eq!(logged, [json!(1), json!(2)]);

    // When a breakpoint whose condition is false is set on another device
    s.wf(&["start-device", "--device", "c"]);
    s.wf(&["open-link", &s.base, "--device", "c"]);
    let conditional = out(&["set-breakpoint", "src/math.ts:3:a > 10", "--device", "c"]);
    s.eval_json("c", "JSON.stringify(window.run())");
    // Then it resolves, nothing holds the page and nothing is recorded
    assert_eq!(conditional["resolved"], json!(true), "{conditional}");
    assert_eq!(s.rpc("debugHits", json!({ "name": "c" }))["hits"], json!([]));

    // Given a page whose timer runs tick() (src/loop.ts) every second, slower than the device frame's own 300 ms timer
    s.wf(&["start-device", "--device", "l"]);
    s.wf(&["open-link", &format!("{}/loop.html", s.origin), "--device", "l"]);
    // When stepping and evaluating before any pause
    let early_step = s.wf(&["debug-step", "--device", "l"]);
    let early_eval = s.wf(&["debug-eval", "ticks", "--device", "l"]);
    // Then both fail saying it is not paused and how to pause
    let (step_error, eval_error) = (line(&early_step)["error"].as_str().unwrap_or_default().to_string(), line(&early_eval)["error"].as_str().unwrap_or_default().to_string());
    assert!(early_step.exit_code == 1 && step_error.contains("not paused") && step_error.contains("debug-pause") && step_error.contains("set-breakpoint"), "{}", early_step.stdout);
    assert!(early_eval.exit_code == 1 && eval_error.contains("not paused"), "{}", early_eval.stdout);

    // When it is paused, stepped over, read, stepped sideways, and resumed
    let paused = out(&["debug-pause", "--device", "l"]);
    let stepped = out(&["debug-step", "over", "--device", "l"]);
    let ticks = out(&["debug-eval", "ticks", "--device", "l"]);
    let next = out(&["debug-eval", "next", "--device", "l"]);
    let sideways = s.wf(&["debug-step", "sideways", "--device", "l"]);
    let resumed = out(&["debug-resume", "--device", "l"]);
    // Then it is held at tick's first statement in the original file, then on the next line where the local has its value; an
    // unknown step kind names the kinds; and once resumed the timer counts again
    assert_eq!((paused["paused"].clone(), paused["function"].clone(), paused["file"].clone(), paused["line"].clone(), paused["frames"][0]["mapped"].clone()), (json!(true), json!("tick"), json!("src/loop.ts"), json!(3), json!(true)), "{paused}");
    assert!(paused["locals"].as_object().is_some_and(|l| l.contains_key("next")), "{paused}");
    assert_eq!((stepped["function"].clone(), stepped["line"].clone()), (json!("tick"), json!(4)), "{stepped}");
    assert_eq!((next["type"].clone(), next["value"].as_i64(), next["file"].clone(), next["line"].clone()), (json!("number"), ticks["value"].as_i64().map(|t| t + 1), json!("src/loop.ts"), json!(4)), "{ticks} {next}");
    assert!(sideways.exit_code == 2 && line(&sideways)["error"].as_str().unwrap().contains("over, into or out"), "{}", sideways.stdout);
    assert_eq!(resumed, json!({ "resumed": true, "paused": false }));
    let before = s.eval_json("l", "JSON.stringify(window.ticks)");
    let ticked = waits::wait_until("the resumed loop ticks again", Duration::from_secs(10), || (s.eval_json("l", "JSON.stringify(window.ticks)").as_i64() > before.as_i64()).then_some(()));
    assert!(ticked.is_ok(), "{before}");
}
