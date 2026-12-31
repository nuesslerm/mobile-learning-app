use crate::browser_support::{parse, Attached};
use crate::support::{Aux, MockReply, MockServer};
use serde_json::{json, Value};
use regex::Regex;

#[test]
fn an_attached_session_proxies_stubs_and_forwards_network_and_feeds_fake_media() {
    let a = Attached::start();
    a.open().unwrap();

    // When a pattern is proxied and the page fetches across origins
    let server = MockServer::start(None);
    let cors = |body: Value| {
        let mut reply = MockReply::json(200, body);
        reply.headers.insert("Access-Control-Allow-Origin".into(), "*".into());
        reply
    };
    server.routes(&[("GET /api", cors(json!({ "ok": 1 }))), ("POST /api/plan", cors(json!({ "live": true }))), ("GET /api/other", cors(json!({ "live": true })))]);
    a.go("data:text/html,<p>x</p>").unwrap();
    let base = format!("http://127.0.0.1:{}", server.port);
    let on = a.rpc("networkProxy", json!({ "pattern": "**/api", "enable": true }));
    let answer = a.eval(&format!("fetch('{base}/api').then(r => r.json())"));
    let proxied: Vec<_> = server.requests().into_iter().filter(|r| r.url == "/api").collect();
    let off = a.rpc("networkProxy", json!({ "pattern": "**/api", "enable": false }));
    // Then the request is sent without browser headers and the page reads the answer
    assert_eq!((on, answer, off), (json!({ "active": true, "pattern": "**/api" }), "{\"ok\":1}".to_string(), json!({ "active": false, "pattern": "**/api" })));
    assert!(proxied.len() == 1 && !proxied[0].headers.contains_key("sec-fetch-site"), "{proxied:?}");

    // When a route is stubbed over the proxy and the page posts to it and fetches another
    server.clear();
    a.rpc("networkProxy", json!({ "pattern": "*/api/*", "enable": true }));
    let stub = a.rpc("networkStub", json!({ "method": "POST", "pattern": "*/api/plan", "body": "{\"edits\":[1]}", "contentType": "application/json", "status": 201 }));
    let stubbed = a.eval(&format!("fetch('{base}/api/plan', {{method: 'POST', headers: {{'content-type': 'application/json'}}, body: '{{}}'}}).then(async r => r.status + ' ' + await r.text())"));
    let other = a.eval(&format!("fetch('{base}/api/other').then(r => r.json())"));
    let hits = a.rpc("networkStubHits", json!({ "clear": false }))["hits"].as_array().cloned().unwrap_or_default();
    let cleared = a.rpc("networkUnstub", json!({}));
    // Then the canned answer wins over the proxy, the other route reaches the server, and the hit is recorded
    assert_eq!((stub["status"].clone(), parse(&stubbed), other), (json!(201), json!("201 {\"edits\":[1]}"), "{\"live\":true}".to_string()));
    let seen: Vec<String> = server.requests().into_iter().map(|r| r.url).collect();
    assert!(!seen.contains(&"/api/plan".to_string()) && seen.contains(&"/api/other".to_string()), "{seen:?}");
    assert_eq!((hits.len(), hits[0]["method"].as_str(), hits[0]["status"].as_i64(), cleared["removed"].clone()), (1, Some("POST"), Some(201), json!(1)));

    // When a tailnet URL is navigated to through a SOCKS listener that joins the tailnet host to the server
    server.routes(&[("GET /hello", MockReply::json(200, json!({ "hi": "tailnet" })))]);
    let log = a.repo.join("socks.log");
    let socks = Aux::spawn(&format!(
        "const net=require('net'),fs=require('fs');net.createServer(c=>{{c.once('data',()=>{{c.write(Buffer.from([5,0]));c.once('data',r=>{{fs.appendFileSync({log:?},r.subarray(5,5+r[4]).toString()+':'+r.readUInt16BE(5+r[4])+'\\n');const up=net.connect({},'127.0.0.1',()=>{{c.write(Buffer.from([5,0,0,1,0,0,0,0,0,0]));c.pipe(up);up.pipe(c)}});up.on('error',()=>c.destroy())}})}})}}).listen(0,'127.0.0.1',function(){{console.log(this.address().port)}})",
        server.port,
        log = log.display().to_string()
    ));
    let socks_port = socks.port.to_string();
    a.wf(&["stop"]);
    a.open_in(&[("WF_SOCKS_PORT", socks_port.as_str())]).unwrap();
    let tailnet = a.go("http://100.101.102.103:8080/hello").unwrap();
    // Then the page loads through a loopback forward and the result names the original URL
    assert_eq!(tailnet["tailnetForwardedFrom"], json!("http://100.101.102.103:8080/hello"));
    assert!(Regex::new(r"^http://127\.0\.0\.1:\d+/hello$").unwrap().is_match(tailnet["navigated"].as_str().unwrap()), "{tailnet}");
    assert!(a.eval("document.body.innerText").contains("tailnet"));
    assert!(std::fs::read_to_string(&log).unwrap().contains("100.101.102.103:8080"));

    // When a navigation names an Expo path (nothing sends one now) with the old shared-Metro variable pointing at a server, and
    // then a navigation names that server by URL
    server.routes(&[("GET /hello", MockReply::json(200, json!({ "hi": "metro" })))]);
    let origin = format!("http://localhost:{}", server.port);
    a.wf(&["stop"]);
    a.open_in(&[("WF_SHARED_METRO_URL", origin.as_str())]).unwrap();
    let heard = server.requests().len();
    let by_path = a.call("navigate", json!({ "path": "hello" }));
    let heard_after_path = server.requests().len();
    let by_url = a.go(&format!("{origin}/hello"));
    // Then the path is refused naming --url and the server heard nothing, while the URL reaches it (so a request would have been seen)
    assert!(by_path.as_ref().is_err_and(|e| e.contains("Provide --url") && !e.contains("--path")), "{by_path:?}");
    assert_eq!(heard_after_path, heard);
    assert_eq!(by_url, Ok(json!({ "navigated": format!("{origin}/hello") })));
    assert!(server.requests().len() > heard_after_path && a.eval("document.body.innerText").contains("metro"));

    // When a picture goes to the camera and a client attempts the retired microphone operation
    let png = a.repo.join("pic.png");
    std::fs::write(&png, "png").unwrap();
    let png = png.display().to_string();
    a.go("data:text/html,<p>x</p>").unwrap();
    a.eval("globalThis.__mcpFakeCameraSet = async (s) => ({ width: 640, height: 480 })");
    let audio = a.call("audioInject", json!({ "path": "clip.wav" }));
    let camera = a.rpc("cameraInject", json!({ "path": png }));
    // Then only the camera accepts the input
    assert!(audio.is_err(), "{audio:?}");
    assert_eq!(camera, json!({ "path": png, "width": 640, "height": 480, "frames": 1 }));

    // When an image of an unknown type or a missing one is injected
    let odd = a.repo.join("clip.xyz");
    std::fs::write(&odd, "x").unwrap();
    let unknown = a.call("cameraInject", json!({ "path": odd.display().to_string() }));
    let missing = a.call("cameraInject", json!({ "path": "/nope.png" }));
    // Then each fails with its own message
    assert!(unknown.as_ref().unwrap_err().contains("cannot show \".xyz\""), "{unknown:?}");
    assert!(missing.as_ref().unwrap_err().contains("camera-inject file not found: /nope.png"), "{missing:?}");
}
