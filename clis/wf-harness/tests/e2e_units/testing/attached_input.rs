use crate::browser_support::Attached;
use serde_json::{json, Value};
use regex::Regex;

const INTERACTIVE: &str = "data:text/html,<button id=b>Go</button><input id=i value=ab><script>window.log=[];document.addEventListener('click',e=>log.push('click:'+e.target.id));document.addEventListener('keydown',e=>log.push('key:'+e.key));</script>";

#[test]
fn an_attached_session_taps_types_drags_strokes_and_swipes_like_a_user() {
    let a = Attached::start();
    a.open().unwrap();

    // When an element is tapped by its snapshot ref and by a selector, and a selector matching nothing is tapped
    a.go(INTERACTIVE).unwrap();
    let snapshot = a.rpc("snapshot", json!({}))["yaml"].as_str().unwrap().to_string();
    let reference = Regex::new(r#"button "Go" \[ref=(f?\d*e\d+)\]"#).unwrap().captures(&snapshot).map(|c| c[1].to_string()).unwrap_or_else(|| "missing".into());
    let by_ref = a.rpc("tap", json!({ "ref": reference, "indicator": false }));
    let by_selector = a.rpc("tap", json!({ "ref": "#b", "indicator": false }));
    let nothing = a.call("tap", json!({ "ref": "#nope", "indicator": false }));
    let no_focus = a.call("press", json!({ "key": "Enter", "repeat": 1 }));
    // Then it is clicked at its centre with a mouse, the missing ref is named, and a key with nothing focused says to tap a field
    let at = |t: &Value| (t["tapped"].clone(), t["x"].as_f64(), t["y"].as_f64(), t["pointer"].clone());
    assert_eq!((at(&by_ref), at(&by_selector)), ((json!(reference), Some(25.0), Some(19.0), json!("mouse")), (json!("#b"), Some(25.0), Some(19.0), json!("mouse"))));
    assert_eq!(a.eval_json("JSON.stringify(window.log)"), json!(["click:b", "click:b"]));
    assert!(nothing.as_ref().unwrap_err().contains("tap: no element resolved for ref \"#nope\""), "{nothing:?}");
    assert!(no_focus.as_ref().unwrap_err().contains("press: nothing editable has focus -- tap a field first"), "{no_focus:?}");

    // When a field is typed into, keyed and submitted
    a.go(INTERACTIVE).unwrap();
    let typed = a.rpc("type", json!({ "ref": "#i", "text": "hello", "indicator": false }));
    let pressed = a.rpc("press", json!({ "key": "Backspace", "repeat": 2 }));
    let enter = a.rpc("press", json!({ "key": "Enter", "repeat": 1 }));
    let keyed = a.eval_json("JSON.stringify([window.log, document.getElementById(\"i\").value])");
    a.go(INTERACTIVE).unwrap();
    a.rpc("type", json!({ "ref": "#i", "text": "X", "submit": true, "indicator": false }));
    // Then the field and the key log follow
    assert_eq!((typed["typed"].clone(), pressed, enter), (json!("#i"), json!({ "key": "Backspace", "repeat": 2 }), json!({ "key": "Enter", "repeat": 1 })));
    assert_eq!(keyed, json!([["key:Backspace", "key:Backspace", "key:Enter"], "hel"]));
    assert_eq!(a.eval_json("JSON.stringify([window.log, document.getElementById(\"i\").value])"), json!([["key:Enter"], "X"]));

    // When text is typed at a caret, with human timing, and with the focus elsewhere
    a.go("data:text/html,<input id=i value=xy><input id=j><script>window.keys=[];i.addEventListener('keydown',e=>keys.push(e.key));i.focus();i.setSelectionRange(1,1)</script>").unwrap();
    let out = a.rpc("type", json!({ "ref": "#i", "text": "ab", "atCaret": true, "indicator": false }));
    let human = a.rpc("type", json!({ "ref": "#i", "text": "abc", "atCaret": true, "human": true, "indicator": false }));
    a.eval("j.focus()");
    let elsewhere = a.call("type", json!({ "ref": "#i", "text": "a", "atCaret": true }));
    // Then the keys go one by one into the caret, a thumb's gaps are 150 ms and more, and typing away from the focus is refused
    assert_eq!((out["typed"].as_str(), out["mode"].as_str(), out["keys"].as_f64()), (Some("#i"), Some("caret"), Some(2.0)));
    assert!(out["interKeyP50Ms"].as_f64().unwrap() >= 30.0 && human["interKeyP50Ms"].as_f64().unwrap() >= 150.0, "{out} {human}");
    assert!(a.eval("i.value").starts_with("\"xab"), "{}", a.eval("i.value"));
    assert!(elsewhere.as_ref().unwrap_err().contains("type --at-caret: focus is not in \"#i\" -- tap where the caret should go first"), "{elsewhere:?}");

    // When a box is dragged far and in two steps
    a.go("data:text/html,<div id=d style='position:absolute;left:20px;top:30px;width:60px;height:40px;background:red'></div><script>window.log=[];for(const t of ['mousedown','mousemove','mouseup'])addEventListener(t,e=>log.push(t[5]+':'+e.clientX+','+e.clientY+':'+e.buttons));</script>").unwrap();
    let long = a.rpc("drag", json!({ "ref": "#d", "dx": 120, "dy": 60, "indicator": false }));
    let short = a.rpc("drag", json!({ "ref": "#d", "dx": -10, "dy": 0, "steps": 2, "indicator": false }));
    // Then the page sees a press, equal moves and a release at the same coordinates
    assert_eq!((long["dragged"].clone(), short["dragged"].clone()), (json!("#d"), json!("#d")));
    let mut expected: Vec<String> = vec!["m:50,50:0".into(), "d:50,50:1".into()];
    expected.extend((0..12).map(|i| format!("m:{},{}:1", 60 + i * 10, 55 + i * 5)));
    expected.extend(["u:170,110:0", "m:50,50:0", "d:50,50:1", "m:45,50:1", "m:40,50:1", "u:40,50:0"].map(String::from));
    assert_eq!(a.eval_json("JSON.stringify(window.log)"), json!(expected));

    // When a path is stroked in fractions, then in pixels
    a.go("data:text/html,<div id=d style='position:absolute;left:20px;top:30px;width:100px;height:80px;background:red'></div><script>window.log=[];for(const t of ['mousedown','mousemove','mouseup'])addEventListener(t,e=>log.push(t[5]+':'+e.clientX.toFixed(0)+','+e.clientY.toFixed(0)+':'+e.buttons));</script>").unwrap();
    let fractions = a.rpc("stroke", json!({ "ref": "#d", "points": [{ "x": 0.1, "y": 0.9 }, { "x": 0.5, "y": 0.1 }, { "x": 0.9, "y": 0.9 }], "samplesPerSegment": 3, "indicator": false }));
    let pixels = a.rpc("stroke", json!({ "ref": "#d", "units": "px", "points": [{ "x": 0, "y": 0 }, { "x": 40, "y": 40 }], "samplesPerSegment": 4, "indicator": false }));
    // Then the page sees the sampled points
    let shape = |s: &Value| (s["stroked"].clone(), s["points"].clone(), s["samples"].clone(), s["pointer"].clone());
    assert_eq!((shape(&fractions), shape(&pixels)), ((json!("#d"), json!(3), json!(7), json!("mouse")), (json!("#d"), json!(2), json!(5), json!("mouse"))));
    assert_eq!(a.eval_json("JSON.stringify(window.log)"), json!(["m:30,102:0", "d:30,102:1", "m:43,80:1", "m:56,59:1", "m:70,38:1", "m:83,59:1", "m:96,80:1", "m:110,102:1", "u:110,102:0", "m:20,30:0", "d:20,30:1", "m:30,40:1", "m:40,50:1", "m:50,60:1", "m:60,70:1", "u:60,70:0"]));

    // When a stroke is drawn plainly and as a human, truncated, and wobbled
    a.go("data:text/html,<body style=\"margin:0\"><div id=b style=\"width:300px;height:100px\"></div><script>window.log=[];for(const t of ['mousedown','mousemove','mouseup'])document.addEventListener(t,e=>log.push([t,e.clientX,e.clientY]))</script>").unwrap();
    let two = json!([{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }]);
    let plain = a.rpc("stroke", json!({ "ref": "#b", "indicator": false, "points": two }));
    let human = a.rpc("stroke", json!({ "ref": "#b", "indicator": false, "human": true, "points": two }));
    a.eval("window.log.length = 0");
    let five = json!([{ "x": 0, "y": 0.5 }, { "x": 0.25, "y": 0.5 }, { "x": 0.5, "y": 0.5 }, { "x": 0.75, "y": 0.5 }, { "x": 1, "y": 0.5 }]);
    a.rpc("stroke", json!({ "ref": "#b", "indicator": false, "points": five, "samplesPerSegment": 10, "transform": { "truncate": 0.5 } }));
    let half = a.events();
    a.eval("window.log.length = 0");
    a.rpc("stroke", json!({ "ref": "#b", "indicator": false, "points": five, "samplesPerSegment": 10, "transform": { "wobble": 0.05, "wobbleSeed": 3 } }));
    let wobbled = a.events();
    // Then the human stroke is sampled per frame with more samples, the truncated one stops halfway, and the wobble stays near the line
    assert!(human["samples"].as_f64() > plain["samples"].as_f64() && human["ms"].as_f64().unwrap() >= 240.0, "{plain} {human}");
    assert_eq!(half.last().unwrap(), &("mouseup".to_string(), 150.0, 50.0));
    assert_eq!(wobbled.iter().find(|e| e.0 == "mousedown").unwrap(), &("mousedown".to_string(), 0.0, 50.0));
    assert_eq!(wobbled.last().unwrap(), &("mouseup".to_string(), 300.0, 50.0));
    let moves: Vec<_> = wobbled.iter().filter(|e| e.0 == "mousemove").collect();
    assert!(moves.iter().any(|e| e.2 != 50.0) && moves.iter().all(|e| (e.2 - 50.0).abs() <= 5.0), "{moves:?}");

    // When a scrollable box is swiped from a point, and a swipe names neither a ref nor a point
    a.go("data:text/html,<body style=\"margin:0\"><div id=s style=\"height:400px;overflow:auto\"><div style=\"height:3000px\"></div></div>").unwrap();
    let swipe = a.rpc("swipe", json!({ "from": { "x": 100, "y": 300 }, "dx": 0, "dy": -200, "indicator": false }));
    let nowhere = a.call("swipe", json!({ "dx": 0, "dy": -50 }));
    // Then the scroller under the point moves by what the client reports, and the other says what is missing
    assert_eq!((swipe["from"]["x"].as_f64(), swipe["from"]["y"].as_f64(), swipe["to"]["x"].as_f64(), swipe["to"]["y"].as_f64(), swipe["scrolled"]["dx"].as_f64()), (Some(100.0), Some(300.0), Some(100.0), Some(100.0), Some(0.0)));
    let dy = swipe["scrolled"]["dy"].as_f64().unwrap();
    assert!(dy > 0.0 && a.eval("document.getElementById('s').scrollTop") == format!("{dy}"), "{swipe}");
    assert!(nowhere.as_ref().unwrap_err().contains("swipe: pass --ref or --from"), "{nowhere:?}");

    // When a tap, a drag, a stroke and a swipe run with indicators on, then off, then tinted
    a.go("data:text/html,<body style=\"margin:0\"><div id=b style=\"width:300px;height:100px;overflow:auto\"><div style=\"height:600px\"></div></div>").unwrap();
    let count = |id: &str| -> f64 { a.eval(&format!("document.querySelectorAll('[data-testid=\"{id}\"]').length")).trim().parse().unwrap() };
    a.rpc("tap", json!({ "ref": "#b" }));
    a.rpc("drag", json!({ "ref": "#b", "dx": 40, "dy": 0 }));
    a.rpc("stroke", json!({ "ref": "#b", "points": [{ "x": 0, "y": 0.5 }, { "x": 1, "y": 0.5 }] }));
    a.rpc("swipe", json!({ "from": { "x": 100, "y": 50 }, "dx": 0, "dy": -30 }));
    let shown = (count("wf-browser-tap-indicator"), count("wf-browser-drag-indicator"), count("wf-browser-stroke-indicator"));
    a.eval("document.querySelectorAll(\"[data-testid^=wf-browser]\").forEach(e=>e.remove())");
    a.rpc("tap", json!({ "ref": "#b", "indicator": false }));
    let off = count("wf-browser-tap-indicator");
    a.rpc("tap", json!({ "ref": "#b", "indicator": "#ff0000" }));
    let tint = a.eval("document.querySelector('[data-testid=\"wf-browser-tap-indicator\"]').style.background");
    // Then the page shows the marker of each kind, none when off, and the tint asked for
    assert_eq!((shown, off), ((1.0, 2.0, 1.0), 0.0));
    assert!(tint.contains("rgb(255, 0, 0)"), "{tint}");

    // When files are armed and a file input is tapped, and a missing file is armed
    let file = a.repo.join("note.txt");
    std::fs::write(&file, "hello").unwrap();
    let path = file.display().to_string();
    a.go("data:text/html,<input id=f type=file><script>document.getElementById(\"f\").addEventListener(\"change\",e=>{window.got=[...e.target.files].map(x=>x.name)})</script>").unwrap();
    let armed = a.rpc("upload", json!({ "paths": [path] }));
    a.rpc("tap", json!({ "ref": "#f" }));
    let missing = a.call("upload", json!({ "paths": ["/nope/missing.txt"] }));
    // Then the page receives them without a picker, and the missing file is named
    assert_eq!((armed, a.eval("window.got")), (json!({ "armed": [path], "delivered": [] }), "[\"note.txt\"]".to_string()));
    assert!(missing.as_ref().unwrap_err().contains("upload file not found: /nope/missing.txt"), "{missing:?}");
}
