use crate::browser_support::{parse, line, Attached, browser_session, serve_page};
use crate::support::{after_each_draw, repo_root};
use serde_json::{json, Value};
use std::time::Duration;

const TAMIL_PAD_PAGE: &str = "<!doctype html><title>pad</title><meta name=viewport content=\"width=device-width,initial-scale=1\"><body style=\"margin:0;font:16px sans-serif\">\
<p data-testid=\"TamilPracticeStrokeStep\" style=\"margin:16px\"></p>\
<div data-testid=\"TamilPracticeCanvasSurface\" style=\"margin:16px;width:300px;height:300px;border:1px solid #ccc;touch-action:none\"><svg width=\"300\" height=\"300\"></svg></div>\
<script>const guides = ['M 30 60 L 270 60', 'M 150 90 L 150 260', 'M 30 280 L 270 280']; let index = 0;\
const pad = document.querySelector('[data-testid=TamilPracticeCanvasSurface]'), step = document.querySelector('[data-testid=TamilPracticeStrokeStep]');\
const show = () => { const g = guides[index] || ''; pad.dataset.activeGuide = g; const svg = pad.querySelector('svg');\
svg.innerHTML = g ? `<path data-testid=\"TamilPracticeCanvasActiveGuide\" d=\"${g}\" stroke=\"green\" stroke-width=\"10\" fill=\"none\"/>` : '';\
step.textContent = g ? `Stroke ${index + 1} of ${guides.length}` : `All ${guides.length} strokes written`;\
if (!g) { const b = document.createElement('span'); b.dataset.testid = 'TamilPracticeStrokeScore'; b.textContent = '100% ON THE LINE'; step.after(b); } };\
pad.addEventListener('pointerup', () => setTimeout(() => { index += 1; show(); }, 50)); show();</script></body>";

#[test]
fn a_traced_letter_goes_on_to_its_next_stroke_as_soon_as_that_strokes_guide_shows() {
    // Given the Tamil writing test case and a pad whose letter takes three strokes, the badge showing only after the last
    let s = browser_session("wf-flow-browser-tamil-", &serve_page(TAMIL_PAD_PAGE));
    let guide = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/flow/fixtures/trace/tamil-guide.lua");
    std::fs::copy(guide, s.repo.join("tamil-guide.lua")).unwrap();

    // When the test case traces the letter
    let base = format!("--env=base={}", s.base);
    let r = s.wf(&["test", "tamil-guide.lua", "--no-record", "--test-output-dir", "rec", &base]);

    // Then each stroke is drawn once, and the wait after it ends when the next stroke's guide shows rather than after its
    // 2 s bound: the user starts that stroke at once, and the last one ends at the badge, whose score is read
    let text = format!("{}{}", r.stdout, r.stderr);
    assert_eq!(r.exit_code, 0, "{text}");
    let report: Value = serde_json::from_str(&std::fs::read_to_string(s.repo.join("rec/report.json")).unwrap()).unwrap();
    let (waits, gaps) = after_each_draw(&report);
    assert_eq!(waits, ["hit", "hit", "hit"], "{gaps:?}");
    assert!(gaps.iter().all(|&ms| ms < 2000), "ms from one stroke to the next: {gaps:?}");
    assert!(text.contains("uyirmei-k letter 1 attempt 1: drew=true, next guide: Stroke 2 of 3") && text.contains("uyirmei-k letter 1 attempt 2: drew=true, next guide: Stroke 3 of 3"), "{text}");
    assert!(text.contains("uyirmei-k/1\t100% ON THE LINE\tok"), "{text}");
}

#[test]
fn given_a_template_painted_a_moment_after_its_pad_stands_still_when_traced_then_the_trace_waits_for_it() {
    // Given a pad that stands still from the start and gets its template 400 ms later, as a glyph does once its font loads
    let page = r##"<!doctype html><svg id="pad" data-testid="pad" width="180" height="100" style="display:block;margin:100px 24px;background:white;touch-action:none"></svg>
      <output id="drawn" data-testid="drawn"></output><script>
      setTimeout(() => { pad.innerHTML = '<polyline points="20,50 160,50" fill="none" stroke="#999" stroke-width="3"/>'; }, 400);
      addEventListener('pointerup', () => { drawn.textContent = 'drawn'; });
    </script>"##;
    let browser = browser_session("wf-browser-template-late-", &serve_page(page));
    browser.wf(&["start-device", "--headless", "--device", "template"]);
    browser.wf(&["open-link", &browser.base, "--device", "template"]);

    // When the browser traces the template right away
    let run = browser.wf(&["draw-strokes-on", "--id", "pad", "--source", "template", "--human=false", "--device", "template"]);

    // Then the stroke is drawn once the template shows
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let drawn = browser.wf(&["get-element", "--id", "drawn", "--device", "template"]);
    assert_eq!(line(&drawn)["result"]["text"], json!("drawn"), "{}{}", drawn.stdout, drawn.stderr);
}

#[test]
fn given_a_dense_template_when_traced_then_short_turns_do_not_oversample() {
    // Given a template below the device frame's simulated status bar
    let vertices: Vec<_> = (0..19).map(|i| (f64::from(12 + i * 8), if i % 2 == 0 { 25.0 } else { 33.0 })).collect();
    let points = vertices.iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(" ");
    let page = format!(r##"<!doctype html><svg id="pad" data-testid="pad" width="180" height="100"
      style="display:block;margin:100px 24px;background:white;touch-action:none">
      <polyline points="{points}" fill="none" stroke="#999" stroke-width="3" stroke-linejoin="round"/>
    </svg><output id="drawn" data-testid="drawn"></output><script>
      const points = [];
      function record(event) {{
        const box = pad.getBoundingClientRect();
        points.push([event.clientX - box.left, event.clientY - box.top]);
      }}
      addEventListener('pointerdown', record);
      addEventListener('pointermove', event => {{ if (event.buttons) record(event); }});
      addEventListener('pointerup', event => {{ record(event); drawn.textContent = JSON.stringify(points); }});
    </script>"##);
    let browser = browser_session("wf-browser-template-density-", &serve_page(&page));
    browser.wf(&["start-device", "--headless", "--device", "template"]);
    browser.wf(&["open-link", &browser.base, "--device", "template"]);

    // When the browser traces the raster template
    let run = browser.wf(&["draw-strokes-on", "--id", "pad", "--source", "template", "--human=false", "--device", "template"]);

    // Then it visits every turn within the sample budget
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let result = &line(&run)["result"];
    assert!(matches!(result["points"].as_u64(), Some(1..=180)), "{result}");
    let drawn = browser.wf(&["get-element", "--id", "drawn", "--device", "template"]);
    assert_eq!(drawn.exit_code, 0, "{}{}", drawn.stdout, drawn.stderr);
    let drawn: Vec<[f64; 2]> = serde_json::from_str(line(&drawn)["result"]["text"].as_str().unwrap()).unwrap();
    for &(x, y) in &vertices[1..vertices.len() - 1] {
        assert!(drawn.iter().any(|[dx, dy]| (dx - x).hypot(dy - y) <= 6.0),
                "the trace missed the turn at ({x}, {y}): {drawn:?}");
    }
}

#[test]
fn given_a_recording_marker_when_tracing_a_template_then_only_the_template_is_drawn() {
    let page = r#"<!doctype html><style>
      body { margin: 0; background: white; }
      #pad { position: relative; width: 260px; height: 220px; margin: 20px; background: white; }
      .line { position: absolute; background: #aaa; }
      #marker { position: absolute; left: 168px; top: 42px; width: 26px; height: 26px; border-radius: 50%;
        background: #2f7dff; color: white; border: 2px solid white; box-shadow: 0 1px 3px #0007;
        pointer-events: none; display: grid; place-items: center; }
    </style><div id="pad" data-testid="pad">
      <div class="line" style="left:35px;top:30px;width:14px;height:130px"></div>
      <div class="line" style="left:35px;top:146px;width:106px;height:14px"></div>
    </div><script>
      if (location.search) pad.insertAdjacentHTML('beforeend', '<div id="marker" data-testid="wf-browser-tap-indicator">3</div>');
    </script>"#;
    let browser = browser_session("wf-browser-template-marker-", &serve_page(page));
    browser.wf(&["start-device", "--headless", "--device", "template"]);
    let trace = |url: &str| {
        browser.wf(&["open-link", url, "--device", "template"]);
        let run = browser.wf(&["draw-strokes-on", "--id", "pad", "--source", "template", "--human=false", "--device", "template"]);
        assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
        line(&run)["result"].clone()
    };

    let clean = trace(&browser.base);
    let marked = trace(&format!("{}?marker=1", browser.base));
    let marker = browser.wf(&["get-element", "--id", "wf-browser-tap-indicator", "--device", "template"]);

    assert_eq!(marked, clean);
    assert_eq!(marker.exit_code, 0, "{}{}", marker.stdout, marker.stderr);
    assert!(!line(&marker)["result"].is_null(), "{}", marker.stdout);
}

#[test]
fn an_attached_session_traces_a_lesson_pad_and_serves_the_device_frame() {
    let a = Attached::start();
    a.open().unwrap();

    // When a pad that publishes a two-part guide is traced
    a.go("data:text/html,<body style=\"margin:0\"><div id=pad data-active-guide=\"M 10 10 L 90 10 M 10 30 L 90 30\" style=\"width:100px;height:50px;margin:20px\"></div><script>window.log=[];for(const t of ['mousedown','mousemove','mouseup'])document.addEventListener(t,e=>log.push([t,e.clientX,e.clientY]))</script>").unwrap();
    let guide = a.rpc("trace", json!({ "ref": "#pad", "source": "guide", "indicator": false }));
    let log = a.events();
    // Then the page sees one press, moves and release per subpath, inside the pad
    assert!(guide["strokes"].as_f64() == Some(2.0) && guide["samples"].as_f64().unwrap() > 2.0, "{guide}");
    let of = |kind: &str| -> Vec<(String, f64, f64)> { log.iter().filter(|e| e.0 == kind).cloned().collect() };
    assert_eq!(of("mousedown"), [("mousedown".to_string(), 30.0, 30.0), ("mousedown".to_string(), 30.0, 50.0)]);
    assert_eq!(of("mouseup"), [("mouseup".to_string(), 110.0, 30.0), ("mouseup".to_string(), 110.0, 50.0)]);

    // When a pad showing a faint L template is traced, and one without a guide
    a.go("data:text/html,<body style=\"margin:0\"><div id=pad style=\"position:relative;width:200px;height:100px;margin:20px;background:white\"><div style=\"position:absolute;left:40px;top:15px;width:8px;height:60px;background:%23999\"></div><div style=\"position:absolute;left:40px;top:67px;width:50px;height:8px;background:%23999\"></div></div><script>window.log=[];document.addEventListener('mousedown',e=>log.push(['down',e.clientX,e.clientY]))</script>").unwrap();
    let template = a.rpc("trace", json!({ "ref": "#pad", "source": "template", "indicator": false }));
    let downs = a.events();
    a.go("data:text/html,<div id=pad>x</div>").unwrap();
    let no_guide = a.call("trace", json!({ "ref": "#pad", "source": "guide" }));
    // Then the template's stroke is read off the pixels and drawn from the L's upper end, and the bare pad says it has no guide
    assert_eq!((template["strokes"].as_f64(), downs.len()), (Some(1.0), 1));
    assert!(downs[0].1 >= 60.0 && downs[0].1 <= 68.0 && downs[0].2 <= 45.0, "{:?}", downs[0]);
    assert!(no_guide.as_ref().unwrap_err().contains("trace: \"#pad\" publishes no guide (data-active-guide is empty)"), "{no_guide:?}");

    // When the daemon's device-frame routes are requested (with the built harness)
    let dist = repo_root().join("tooling/browser-harness/dist");
    assert!(dist.join("index.html").exists(), "{} is not built: run `pnpm --filter @tooling/browser-harness run build`", dist.display());
    let host = a.daemon(&[]).trim_start_matches("http://").to_string();
    let get = |path: &str| {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(None).timeout_global(Some(Duration::from_secs(20))).build().into();
        let mut response = agent.get(format!("http://{host}{path}")).call().unwrap();
        let content_type = response.headers().get("content-type").map(|v| v.to_str().unwrap_or_default().to_string());
        (response.status().as_u16(), content_type, response.body_mut().read_to_vec().unwrap())
    };
    let index = std::fs::read(dist.join("index.html")).unwrap();
    let asset = std::fs::read_dir(dist.join("assets")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|f| f.ends_with(".js")).unwrap();
    let (page, spa, js, health, unknown) = (get("/_mcp/device-frame"), get("/_mcp/device-frame/some/client/route"), get(&format!("/_mcp/device-frame/assets/{asset}")), get("/health"), get("/nope"));
    // Then the page, the client-route fallback and the assets come from dist, health answers, and anything else is a JSON 404
    assert_eq!((page.0, page.1.as_deref()), (200, Some("text/html; charset=utf-8")));
    assert!(page.2 == index && spa.2 == index, "the device-frame page differs from dist/index.html");
    assert_eq!((js.0, js.1.as_deref()), (200, Some("text/javascript; charset=utf-8")));
    assert!(js.2 == std::fs::read(dist.join("assets").join(&asset)).unwrap());
    assert_eq!(parse(&String::from_utf8_lossy(&health.2)), json!({ "ok": true }));
    assert_eq!((unknown.0, parse(&String::from_utf8_lossy(&unknown.2))), (404, json!({ "ok": false, "error": "Not found" })));
}
