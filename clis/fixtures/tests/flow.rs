use cli_http::Request;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tempfile::TempDir;

const DEADLINE: Duration = Duration::from_secs(30);

fn command(dir: &Path, name: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wf-fixtures"));
    cmd.arg("fixtures")
        .args(args)
        .env("WF_FIXTURES_DIR", dir)
        .env("WF_FIXTURES_SESSION", name)
        .env("WF_USAGE", "off");
    cmd
}

fn cli(dir: &Path, name: &str, args: &[&str], ok: bool) -> Value {
    let out = waits::output(&mut command(dir, name, args), DEADLINE).unwrap();
    let value: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "missing JSON from {}: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(out.status.success(), ok, "{}: {value}", args[0]);
    assert_eq!(value["ok"], ok, "{value}");
    value
}

struct Lab {
    dir: TempDir,
    child: Child,
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Lab {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let child =
            waits::spawn(command(dir.path(), "a", &["serve"]).stdout(Stdio::null())).unwrap();
        let lab = Self { dir, child };
        waits::wait_until("service ready", DEADLINE, || {
            lab.dir.path().join("service.json").is_file().then_some(())
        })
        .unwrap();
        lab
    }
    fn run(&self, name: &str, args: &[&str]) -> Value {
        cli(self.dir.path(), name, args, true)
    }
    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        path.to_str().unwrap().into()
    }
    fn read(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.dir.path().join(name)).unwrap()).unwrap()
    }
    fn pair(&self, name: &str, ttl: &str) -> Value {
        self.run(name, &["create", ttl]);
        let result = self.run(name, &["launch"]);
        let launch = self.read(&format!("{name}.launch.json"));
        let mut grant = launch.clone();
        grant["token"] = launch["code"].clone();
        assert!(!result
            .to_string()
            .contains(grant["token"].as_str().unwrap()));
        let mut app = post(&grant, "pair", json!({}), 200);
        post(&grant, "pair", json!({}), 401);
        app["url"] = grant["url"].clone();
        app
    }
}

#[test]
fn given_a_live_lab_when_a_browser_requests_access_then_only_local_app_operations_are_allowed() {
    let lab = Lab::start();
    let app = lab.pair("web", "120");
    let base = app["url"].as_str().unwrap();
    let request = |op: &str, origin: &str| {
        Request::new("OPTIONS", &format!("{base}/v1/{op}"))
            .direct()
            .timeout(DEADLINE)
            .header("Origin", origin)
            .header("Access-Control-Request-Method", "POST")
            .send()
            .unwrap()
    };
    let local = "http://127.0.0.1:8800";
    for op in ["pair", "take", "finish"] {
        let preflight = request(op, local);
        assert_eq!(preflight.status, 200);
        assert!(preflight
            .header("Access-Control-Allow-Headers")
            .unwrap()
            .contains("Traceparent"));
        assert_eq!(preflight.header("Access-Control-Allow-Origin"), Some(local));
    }
    assert_eq!(request("inputs", local).status, 403);
    assert_eq!(request("take", "http://localhost.invalid").status, 403);
    assert_eq!(request("pair", "null").status, 403);
    post(&app, "take", json!({"source":"microphone"}), 409);
}

fn post(auth: &Value, op: &str, mut body: Value, status: u16) -> Value {
    let url = auth["url"].as_str().unwrap();
    let key = auth["token"].as_str().unwrap();
    if body["session"].is_null() {
        body["session"] = auth["session"].clone();
    }
    let result = Request::post(&format!("{url}/v1/{op}"))
        .direct()
        .timeout(DEADLINE)
        .header("Authorization", &format!("Bearer {key}"))
        .json(&body)
        .send()
        .unwrap();
    let value: Value = serde_json::from_slice(&result.body).unwrap();
    assert!(!value.to_string().contains(key));
    assert_eq!(result.status, status, "{op}: {}", value["error"]);
    value
}

#[test]
fn generation_reuses_identical_content_only() {
    // Given a fresh local cache
    let dir = tempfile::tempdir().unwrap();
    let image = |text: &str| cli(dir.path(), "a", &["image", text], true);
    // When the same synthetic screenshot is requested twice, then changed
    let a = image("Breadth first");
    let b = image("Breadth first");
    let c = image("Depth first");
    // Then only the repeat is cached and its PNG identity is stable
    assert_eq!(a["cached"], false);
    assert_eq!(b["cached"], true);
    assert_eq!(a["hash"], b["hash"]);
    assert_ne!(a["hash"], c["hash"]);
    assert!(fs::read(a["path"].as_str().unwrap())
        .unwrap()
        .starts_with(b"\x89PNG"));
}

#[test]
fn sessions_reject_foreign_access_and_remove_credentials_on_end_or_expiry() {
    // Given two independently paired clients and different existing clips
    let lab = Lab::start();
    let a = lab.pair("a", "60");
    let b = lab.pair("b", "3");
    let control = lab.read("a.control.json");
    cli(lab.dir.path(), "a", &["serve"], false);
    let source = json!({"source":"microphone"});
    std::thread::scope(|s| {
        for (name, app, bytes, expected) in [("a", &a, b"A", "QQ=="), ("b", &b, b"B", "Qg==")] {
            let lab = &lab;
            let source = source.clone();
            s.spawn(move || {
                let path = lab.file(&format!("{name}.m4a"), bytes);
                lab.run(name, &["upload", "microphone", &path]);
                assert_eq!(
                    post(app, "take", source, 200)["input"]["files"][0]["data"],
                    expected
                );
                lab.run(name, &["upload", "microphone", &path]);
            });
        }
    });
    // When a caller changes sessions or roles
    for op in ["inputs", "report", "end"] {
        post(&control, op, json!({"session":b["session"]}), 401);
        post(&a, op, json!({}), 401);
    }
    post(
        &a,
        "take",
        json!({"session":b["session"],"source":"microphone"}),
        401,
    );
    post(&control, "take", source.clone(), 401);
    // Then ending A cannot affect B and both lose access and session files
    assert_eq!(
        lab.run("a", &["end"])["pending"].as_array().unwrap().len(),
        1
    );
    post(&a, "take", source.clone(), 401);
    post(&control, "report", json!({}), 401);
    assert_eq!(
        lab.run("b", &["report"])["history"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    waits::wait_until("session expiry", DEADLINE, || {
        (!lab.dir.path().join("b.control.json").exists()).then_some(())
    })
    .unwrap();
    post(&b, "take", source, 401);
    for name in ["a", "b"] {
        for kind in ["launch", "control"] {
            assert!(!lab.dir.path().join(format!("{name}.{kind}.json")).exists());
        }
    }
    lab.run("a", &["shutdown"]);
    waits::wait_until("shutdown", DEADLINE, || {
        (!lab.dir.path().join("service.json").exists()).then_some(())
    })
    .unwrap();
}

#[test]
fn lua_driver_and_http_device_observe_separate_events_in_order() {
    // Given a standalone Lua client and a paired HTTP device
    let lab = Lab::start();
    let app = lab.pair("a", "60");
    let file = lab.file("first.m4a", b"1");
    lab.file("second.m4a", b"2");
    lab.file("one.png", b"A");
    lab.file("two.jpg", b"B");
    let script = lab.file(
        "queue.lua",
        br#"
        local root=os.getenv('WF_FIXTURES_DIR')..'/'
        assert(fixtures:wait_until_paired(1000))
        local first,second=root..'first.m4a',root..'second.m4a'
        local old=fixtures:upload('microphone',first)
        local replacement=fixtures:upload('microphone',second)
        local ids=fixtures:queue('microphone',{first,{path=second,speed=4,delayMs=5}})
        assert(ids[2]~=replacement)
        fixtures:upload('photos',{paths={root..'two.jpg',root..'one.png'}})
        fixtures:queue('clipboard',{{text='hint'},{text='unused'}})
        assert(fixtures:wait_until_consumed('microphone').id==replacement)
        assert(fixtures:wait_until_finished('microphone').id==replacement)
        assert(fixtures:wait(ids[1],'cancelled').endedAt)
        assert(fixtures:wait(ids[1],'consumed').consumedAt)
        assert(fixtures:wait_until_finished('microphone').id==ids[2])
        fixtures:assert_queue_empty('microphone')
        assert(not pcall(function() fixtures:assert_queue_empty() end))
        assert(fixtures:report().history[1].id==old)
    "#,
    );
    // When captures are interleaved, the middle recording is cancelled and delivery is retried
    let mut child =
        waits::spawn(command(lab.dir.path(), "a", &["lua", &script]).stdout(Stdio::piped()))
            .unwrap();
    let report = waits::wait_until("Lua inputs", DEADLINE, || {
        let report = lab.run("a", &["report"]);
        (report["pending"].as_array()?.len() == 6).then_some(report)
    })
    .unwrap();
    assert_eq!(report["history"][0]["outcome"], "replaced");
    let take = |source: &str| post(&app, "take", json!({"source":source}), 200);
    let finish = |item: &Value, outcome: &str| {
        post(
            &app,
            "finish",
            json!({"id":item["item"]["id"],"outcome":outcome}),
            200,
        )
    };
    let first = take("microphone");
    assert_eq!(first["input"]["files"][0]["data"], "Mg==");
    let id = first["item"]["id"].as_str().unwrap();
    assert_eq!(lab.run("a", &["wait", id, "consumed", "1000"])["id"], id);
    let failure = cli(lab.dir.path(), "a", &["wait", id, "finished", "50"], false);
    for word in [id, "consumed", "finished", "timeout"] {
        assert!(failure["error"].as_str().unwrap().contains(word))
    }
    finish(&first, "finished");
    let second = take("microphone");
    assert_eq!(second["input"]["files"][0]["data"], "MQ==");
    finish(&second, "cancelled");
    let clipboard = take("clipboard");
    assert_eq!(clipboard["input"]["text"], "hint");
    finish(&clipboard, "finished");
    let photos = take("photos");
    assert_eq!(
        photos["input"]["files"],
        json!([{"mime":"image/jpeg","data":"Qg=="},{"mime":"image/png","data":"QQ=="}])
    );
    finish(&photos, "finished");
    let last = take("microphone");
    assert_eq!(last["input"]["files"], first["input"]["files"]);
    assert_eq!(last["input"]["speed"].as_f64(), Some(4.0));
    assert_eq!(last["input"]["delayMs"], 5);
    assert_eq!(finish(&last, "finished"), finish(&last, "finished"));
    // Then every occurrence is accounted for, including unused and replaced inputs
    waits::wait_until("Lua exit", DEADLINE, || child.try_wait().unwrap()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["pending"].as_array().unwrap().len(), 1);
    assert_eq!(report["history"].as_array().unwrap().len(), 6);
    assert_eq!(report["history"][2]["outcome"], "cancelled");
    post(&app, "take", json!({"source":"microphone"}), 409);
    lab.run("a", &["upload", "microphone", &file]);
    assert_eq!(take("microphone")["input"]["files"][0]["data"], "MQ==");
}

#[test]
fn faults_are_explicit_and_invalid_batches_leave_the_queue_intact() {
    // Given a queued camera denial
    let lab = Lab::start();
    let app = lab.pair("a", "60");
    lab.run("a", &["error", "camera", "denied"]);
    // When the client tries to replace it with a clip
    cli(
        lab.dir.path(),
        "a",
        &["upload", "camera", &lab.file("bad.wav", b"bad")],
        false,
    );
    // Then the failure is still delivered once, separately from absent input
    let denial = post(&app, "take", json!({"source":"camera"}), 200);
    assert_eq!(denial["input"]["error"], "denied");
    post(
        &app,
        "finish",
        json!({"id":denial["item"]["id"],"outcome":"failed"}),
        200,
    );
    assert_eq!(lab.run("a", &["report"])["history"][0]["error"], "denied");
    post(&app, "take", json!({"source":"camera"}), 409);
}
