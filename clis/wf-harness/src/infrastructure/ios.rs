use harness_core::device::{cli, Device, Element, Key, Level, Logpoint, Part, Rect, Sel};
use harness_core::platform::{NoScope, Platform, RunScope};
use harness_core::run_report::Facts;
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
};
use wf_kit::args::{parse_spec, Parsed, Spec};


struct Bridge {
    child: Child,
    responses: BufReader<ChildStdout>,
}
#[derive(Clone, Copy)]
enum Driver {
    Idb,
    Appium,
}

impl Driver {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "idb" => Ok(Self::Idb),
            "appium" => Ok(Self::Appium),
            _ => Err(format!("unknown iOS driver '{value}'; use appium or idb")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Idb => "idb",
            Self::Appium => "appium",
        }
    }

    fn selected(explicit: Option<&str>) -> Result<Self, String> {
        let default = std::env::var("WF_IOS_DRIVER").unwrap_or_else(|_| "idb".into());
        Self::parse(explicit.unwrap_or(&default))
    }
}

struct Simulator {
    udid: String,
    driver: Driver,
    bridge: RefCell<Option<Bridge>>,
    recording: RefCell<Option<(Child, String)>>,
    appium_cli_recording: bool,
}

fn unsupported<T>(what: &str) -> Result<T, String> {
    Err(format!("{what} is unavailable on the iOS simulator"))
}

impl Simulator {
    fn new(udid: String, driver: Driver) -> Self {
        Self {
            udid,
            driver,
            bridge: RefCell::new(None),
            recording: RefCell::new(None),
            appium_cli_recording: false,
        }
    }

    fn call(&self, request: Value) -> Result<Value, String> {
        let span = wf_kit::performance::HarnessSpan::begin("ios", request[0].as_str().unwrap_or("unknown"));
        let result = self.exchange(request);
        span.finish(if result.is_ok() { "ok" } else { "error" });
        result
    }

    fn exchange(&self, request: Value) -> Result<Value, String> {
        let mut bridge = self.bridge.borrow_mut();
        if bridge.is_none() {
            let (script, python) = match self.driver {
                Driver::Idb => ("bridge.py", std::env::var("WF_IDB_PYTHON").unwrap_or_else(|_| "python3".into())),
                Driver::Appium => ("appium.py", "python3".into()),
            };
            let script = wf_kit::root::repo_root().join("clis/wf-harness/src/infrastructure/ios").join(script);
            let mut child = waits::spawn(Command::new(python)
                .arg(script)
                .arg(&self.udid)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped()))
                .map_err(|e| format!("cannot start iOS bridge: {e}"))?;
            let responses = BufReader::new(child.stdout.take().ok_or("missing bridge output")?);
            *bridge = Some(Bridge { child, responses });
        }
        let bridge = bridge.as_mut().unwrap();
        writeln!(
            bridge.child.stdin.as_mut().ok_or("missing bridge input")?,
            "{request}"
        )
        .map_err(|e| e.to_string())?;
        let mut line = String::new();
        bridge
            .responses
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        let response: Value =
            serde_json::from_str(&line).map_err(|e| format!("iOS bridge response: {e}"))?;
        match response["error"].as_str() {
            Some(error) => Err(error.into()),
            None => Ok(response["value"].clone()),
        }
    }

    fn elements(&self, sel: &Sel) -> Result<Vec<Element>, String> {
        if sel.css.is_some() {
            return unsupported("CSS lookup");
        }
        let tree = self.hierarchy()?;
        let screen = self.call(json!(["screen"]))?;
        let mut found = Vec::new();
        for row in tree.as_array().ok_or("invalid accessibility tree")? {
            let text = |key: &str| row[key].as_str().unwrap_or("");
            if row["visible"] == false || sel
                .id
                .as_ref()
                .is_some_and(|p| !p.is_match(text("AXUniqueId")))
                || sel.text.as_ref().is_some_and(|p| {
                    !["AXLabel", "AXValue", "title"]
                        .iter()
                        .any(|k| p.is_match(text(k)))
                })
            {
                continue;
            }
            let frame = &row["frame"];
            let number = |key: &str| frame[key].as_f64().unwrap_or_default();
            let full = Rect {
                left: number("x").round() as i64,
                top: number("y").round() as i64,
                right: (number("x") + number("width")).round() as i64,
                bottom: (number("y") + number("height")).round() as i64,
            };
            let bounds = Rect {
                left: full.left.max(0),
                top: full.top.max(0),
                right: full
                    .right
                    .min(screen["width"].as_i64().ok_or("missing width")?),
                bottom: full
                    .bottom
                    .min(screen["height"].as_i64().ok_or("missing height")?),
            };
            if bounds.left < bounds.right && bounds.top < bounds.bottom {
                let value = ["AXValue", "AXLabel", "title"]
                    .iter()
                    .find_map(|k| row[k].as_str().filter(|s| !s.is_empty()));
                found.push(Element {
                    bounds,
                    full,
                    text: value.map(str::to_string),
                    frame: "native",
                });
            }
        }
        Ok(found)
    }
}

impl Device for Simulator {
    fn platform(&self) -> &'static str {
        "ios"
    }
    fn relaunch_link(&self, link: &str) -> Result<(), String> {
        self.call(json!(["stop"]))?;
        self.open_link(link)
    }
    fn open_link(&self, link: &str) -> Result<(), String> {
        self.call(json!(["open", link])).map(drop)
    }
    fn hierarchy(&self) -> Result<Value, String> {
        self.call(json!(["tree"]))
    }
    fn tap_at(&self, x: f64, y: f64) -> Result<(), String> {
        self.call(json!(["tap", x, y])).map(drop)
    }
    fn tap_element(&self, el: &Element, sel: &Sel) -> Result<(f64, f64), String> {
        let p = (
            (el.bounds.left + el.bounds.right) as f64 / 2.,
            (el.bounds.top + el.bounds.bottom) as f64 / 2.,
        );
        if let (Some(id), Some(_), Some(label)) = (&sel.id, &sel.text, &el.text) {
            if self.call(json!(["tap-labeled-button", id.source(), label]))? == true {
                return Ok(p);
            }
        }
        self.tap_at(p.0, p.1)?;
        Ok(p)
    }
    fn swipe(&self, from: (f64, f64), to: (f64, f64), ms: u64) -> Result<(), String> {
        self.call(json!(["swipe", from, to, ms])).map(drop)
    }
    fn input_text(&self, text: &str) -> Result<(), String> {
        self.call(json!(["text", text])).map(drop)
    }
    fn press_key(&self, key: Key) -> Result<(), String> {
        let code = match key {
            Key::ShiftEnter | Key::CtrlMeta2 | Key::MetaF | Key::MetaG | Key::MetaShiftG | Key::MetaL => return unsupported(key.name()),
            Key::Escape => 41,
            Key::Enter => 40,
            Key::Backspace => 42,
            Key::Tab => 43,
            Key::Left => 80,
            Key::Right => 79,
            Key::Up => 82,
            Key::Down => 81,
            Key::SelectAll => return self.call(json!(["select-all"])).map(drop),
            Key::CtrlEnd => return self.call(json!(["end"])).map(drop),
        };
        self.call(json!(["key", code])).map(drop)
    }
    fn back(&self) -> Result<(), String> {
        unsupported("system Back")
    }
    fn get_element(&self, sel: &Sel) -> Result<Option<Element>, String> {
        Ok(self.elements(sel)?.into_iter().next())
    }
    fn count_matches(&self, sel: &Sel) -> Result<usize, String> {
        Ok(self.elements(sel)?.len())
    }
    fn wait_visibility(&self, sel: &Sel, want: bool, ms: u64) -> Result<bool, String> {
        let start = Instant::now();
        loop {
            harness_core::run_stop::check()?;
            if self.get_element(sel)?.is_some() == want {
                return Ok(true);
            }
            if start.elapsed() >= Duration::from_millis(ms) {
                return Ok(false);
            }
            waits::pace("the next look at the screen", Duration::from_millis(100));
        }
    }
    fn get_device_state(&self, parts: &[Part]) -> Result<Value, String> {
        let mut result = json!({});
        for part in parts {
            result[part.name()] = match part {
                Part::Screen => self.call(json!(["screen"]))?,
                Part::Keyboard => {
                    let shown = self.call(json!(["keyboard"]))?;
                    json!({"visible":shown,"bounds":null})
                }
                Part::Microphone => Value::Null,
            };
        }
        Ok(result)
    }
    fn take_screenshot(&self, path: &str) -> Result<(u32, u32), String> {
        self.call(json!(["screenshot", path]))?;
        harness_core::device::png_size(path)
    }
    fn start_recording(&self, path: &str) -> Result<(), String> {
        if self.appium_cli_recording {
            return self.call(json!(["start-recording", path])).map(drop);
        }
        // The run's SIGTERM reaches the process group. simctl needs SIGINT to finalize the recording.
        let child = waits::spawn(Command::new("/bin/sh")
            .args([
                "-c",
                r#"trap '' TERM; exec xcrun "$@""#,
                "simctl-record",
                "simctl",
                "io",
                &self.udid,
                "recordVideo",
                "--codec=h264",
                path,
            ])
            .stdin(Stdio::null()))
            .map_err(|e| e.to_string())?;
        *self.recording.borrow_mut() = Some((child, path.into()));
        Ok(())
    }
    fn stop_recording(&self) -> Result<Vec<String>, String> {
        if self.appium_cli_recording {
            return self.call(json!(["stop-recording"]))?.as_str().map(|path| vec![path.into()])
                .ok_or_else(|| "Appium did not return a recording path".into());
        }
        let (mut child, path) = self
            .recording
            .borrow_mut()
            .take()
            .ok_or("no simulator recording")?;
        waits::status(Command::new("kill")
            .args(["-INT", &child.id().to_string()]), waits::TOOL_DEADLINE)
            .map_err(|e| e.to_string())?;
        child.wait().map_err(|e| e.to_string())?;
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() == 0 {
            return Err("empty simulator recording".into());
        }
        Ok(vec![path])
    }
    fn draw_strokes_on(
        &self,
        el: &Element,
        _: &Sel,
        source: &str,
        _: bool,
    ) -> Result<Value, String> {
        if source == "template" {
            let screenshot = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
            let path = screenshot
                .path()
                .to_str()
                .ok_or("invalid screenshot path")?;
            self.take_screenshot(path)?;
            let png = std::fs::read(path).map_err(|e| e.to_string())?;
            let screen = self.call(json!(["screen"]))?;
            let bounds = el.bounds;
            let left = bounds.left as f64;
            let top = bounds.top as f64;
            let strokes = harness_core::trace::template_strokes_in_viewport(
                &png,
                screen["width"].as_f64().ok_or("missing screen width")?,
                [
                    left,
                    top,
                    (bounds.right - bounds.left) as f64,
                    (bounds.bottom - bounds.top) as f64,
                ],
            )?;
            if strokes.is_empty() {
                return Err("no writing template is visible".into());
            }
            for stroke in &strokes {
                let points: Vec<_> = stroke.iter().map(|(x, y)| [left + x, top + y]).collect();
                self.call(json!(["stroke", points]))?;
            }
            return Ok(json!({"strokes": strokes.len()}));
        }
        let paths: Value = serde_json::from_str(el.text.as_deref().unwrap_or(""))
            .map_err(|_| "missing simulator tracing geometry")?;
        let strokes = paths[source].as_array().ok_or("missing guide strokes")?;
        if strokes.is_empty() {
            return Err("empty guide".into());
        }
        for stroke in strokes {
            let points = stroke
                .as_array()
                .ok_or("invalid guide")?
                .iter()
                .map(|p| {
                    Ok([
                        el.full.left as f64 + p[0].as_f64().or_else(|| p["x"].as_f64()).ok_or("missing x")?,
                        el.full.top as f64 + p[1].as_f64().or_else(|| p["y"].as_f64()).ok_or("missing y")?,
                    ])
                })
                .collect::<Result<Vec<_>, String>>()?;
            self.call(json!(["stroke", points]))?;
        }
        Ok(json!({"strokes":strokes.len()}))
    }
    fn get_logs(&self, _: Level) -> Result<Vec<String>, String> {
        unsupported("app log capture")
    }
    fn clear_logs(&self) -> Result<usize, String> {
        unsupported("app log capture")
    }
    fn set_microphone_input(&self, _: &str) -> Result<Value, String> {
        unsupported("microphone input")
    }
    fn run_shell(&self, _: &str) -> Result<(String, i32), String> {
        unsupported("device shell")
    }
    fn add_network_stub(&self, _: &Value) -> Result<Value, String> {
        unsupported("network stubs")
    }
    fn get_network_stub_hits(&self) -> Result<Vec<Value>, String> {
        unsupported("network stubs")
    }
    fn get_debug_hits(&self) -> Result<Vec<Value>, String> {
        unsupported("debugger")
    }
    fn arm_logpoints(&self, _: &[Logpoint]) -> Result<(), String> {
        unsupported("logpoints")
    }
    fn shutdown(&self) {
        if let Some(mut b) = self.bridge.borrow_mut().take() {
            drop(b.child.stdin.take());
            let _ = b.child.wait();
        }
    }
}

fn device_id(given: Option<&str>) -> Result<&str, String> {
    given.filter(|id| !id.is_empty()).ok_or_else(|| "select the iOS simulator using --device <UDID>".into())
}

fn open_device(id: &str, driver: Driver) -> Rc<dyn Device> {
    Rc::new(Simulator::new(id.into(), driver))
}

struct Ios(Driver);
impl Platform for Ios {
    fn name(&self) -> &'static str {
        "ios"
    }
    fn usage_options(&self) -> (&'static str, &'static str) {
        ("", " [--driver appium|idb]")
    }
    fn check_options(&self, p: &Parsed) -> Result<(), String> {
        if p.val("cdp-endpoint").is_some() {
            return Err("--cdp-endpoint requires wf browser test".into());
        }
        device_id(p.val("device")).map(drop)
    }
    fn begin_run(&self, _: &str, _: i64, _: &Parsed) -> Box<dyn RunScope> {
        Box::new(NoScope)
    }
    fn open_run_device(&self, p: &Parsed, _: String, f: &mut Facts) -> Result<Rc<dyn Device>, String> {
        let serial = p.val("device");
        f.device = serial.map(str::to_string);
        f.notes.push(format!("iOS driver: {}", self.0.name()));
        Ok(open_device(serial.unwrap_or_default(), self.0))
    }
    fn refuse_option(&self, p: &Parsed) -> Option<String> {
        (!p.values("logpoint").is_empty()).then(|| "logpoints require the browser".into())
    }
    fn before_script(&self, _: &dyn Device, _: &Parsed, _: &mut Facts) {}
    fn pick(&self, given: Option<&str>) -> Result<(Rc<dyn Device>, String), (i32, String)> {
        let id = device_id(given).map_err(|error| (2, error))?;
        let mut device = Simulator::new(id.into(), self.0);
        device.appium_cli_recording = matches!(self.0, Driver::Appium);
        Ok((Rc::new(device), id.into()))
    }
}

/// The simulator through the driver that keeps a session, or none when the other driver is chosen: `screen_tree` and `screen_image` read it then.
pub(crate) fn live_simulator(id: &str, driver: Option<&str>) -> Result<Option<impl Device>, String> {
    Ok(match Driver::selected(driver)? {
        Driver::Appium => Some(Simulator::new(id.into(), Driver::Appium)),
        Driver::Idb => None,
    })
}

fn split_driver(args: &[String]) -> Result<(Driver, Vec<String>), String> {
    let mut explicit = None;
    let mut remaining = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let value = if arg == "--driver" {
            Some(rest.next().filter(|value| !value.starts_with("--")).ok_or("--driver needs appium or idb")?.as_str())
        } else {
            arg.strip_prefix("--driver=")
        };
        if let Some(value) = value {
            if explicit.replace(value).is_some() {
                return Err("give --driver once".into());
            }
        } else {
            remaining.push(arg.clone());
        }
    }
    Ok((Driver::selected(explicit)?, remaining))
}

fn usage_error(error: &str) -> i32 {
    println!("{}", json!({ "ok": false, "error": error }));
    2
}

fn hierarchy(target: &Ios, rest: &[String]) -> i32 {
    let Some(args) = parse_spec(rest, &Spec { values: &["device"], flags: &["json"], ..Spec::NONE }) else {
        return usage_error("usage: wf ios hierarchy --device UDID [--driver appium|idb]");
    };
    let (device, name) = match target.pick(args.val("device")) {
        Ok(device) => device,
        Err((_, error)) => return usage_error(&error),
    };
    let start = Instant::now();
    let result = device.hierarchy().and_then(|tree| {
        if matches!(target.0, Driver::Idb) && tree.as_array().is_some_and(|rows| {
            rows.iter().all(|row| {
                row["type"].is_null() && row["role"].is_null()
                    && row["frame"]["width"].as_f64().unwrap_or(0.0) == 0.0
                    && row["frame"]["height"].as_f64().unwrap_or(0.0) == 0.0
            })
        }) {
            return Err("idb returned an empty accessibility tree. Open the app and retry, or use --driver appium.".into());
        }
        Ok(tree)
    });
    device.shutdown();
    let ms = start.elapsed().as_millis() as u64;
    match result {
        Ok(tree) => {
            println!("{}", json!({ "ok": true, "platform": "ios", "command": "hierarchy", "device": name, "ms": ms, "result": tree }));
            0
        }
        Err(error) => {
            println!("{}", json!({ "ok": false, "platform": "ios", "command": "hierarchy", "device": name, "ms": ms, "error": error }));
            1
        }
    }
}

fn tap_button(driver: Driver, rest: &[String]) -> i32 {
    let usage = "usage: wf ios tap-button --name NAME --label LABEL --device UDID --driver appium";
    let Some(args) = parse_spec(rest, &Spec { values: &["device", "name", "label"], ..Spec::NONE }) else {
        return usage_error(usage);
    };
    let (Some(name), Some(label)) = (args.val("name"), args.val("label")) else {
        return usage_error(usage);
    };
    if !matches!(driver, Driver::Appium) || name.is_empty() || label.is_empty() {
        return usage_error(usage);
    }
    let id = match device_id(args.val("device")) {
        Ok(id) => id,
        Err(error) => return usage_error(&error),
    };
    let device = Simulator::new(id.into(), driver);
    let start = Instant::now();
    let result = device.call(json!(["tap-labeled-button", name, label]));
    device.shutdown();
    let ms = start.elapsed().as_millis() as u64;
    match result {
        Ok(tapped) => {
            println!("{}", json!({"ok":true,"platform":"ios","command":"tap-button","device":id,"ms":ms,"result":{"tapped":tapped == true}}));
            0
        }
        Err(error) => {
            println!("{}", json!({"ok":false,"platform":"ios","command":"tap-button","device":id,"ms":ms,"error":error}));
            1
        }
    }
}

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    if matches!(verb.as_str(), "trust" | "proxy") {
        let script = wf_kit::root::repo_root().join("clis/wf-harness/src/infrastructure/ios/device_network.py");
        let status = waits::status(Command::new("python3").arg(script).arg(verb).args(rest), std::time::Duration::MAX);
        return Some(match status {
            Ok(status) => status.code().unwrap_or(1),
            Err(error) => {
                println!("{}", json!({"ok": false, "platform": "ios", "command": verb, "error": error.to_string()}));
                1
            }
        });
    }
    let (driver, rest) = match split_driver(rest) {
        Ok(parsed) => parsed,
        Err(error) => return Some(usage_error(&error)),
    };
    let ios = Ios(driver);
    match verb.as_str() {
        "test" => harness_core::run::test_for(&ios, &rest),
        "hierarchy" => Some(hierarchy(&ios, &rest)),
        "tap-button" => Some(tap_button(driver, &rest)),
        _ => Some(cli::run(&ios, verb, &rest)),
    }
}

fn idb(device: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = waits::output(Command::new("idb")
        .args(args)
        .args(["--udid", device]), waits::TOOL_DEADLINE)
        .map_err(|err| format!("cannot run idb, the local iOS simulator driver: {err}"))?;
    if !output.status.success() {
        return Err(format!("idb {} failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(output.stdout)
}

/// The accessibility tree of the simulator's screen.
pub(crate) fn screen_tree(device: &str) -> Result<Value, String> {
    serde_json::from_slice(&idb(device, &["ui", "describe-all", "--json"])?).map_err(|err| format!("cannot read idb accessibility tree: {err}"))
}

/// The simulator's screen as a PNG.
pub(crate) fn screen_image(device: &str) -> Result<Vec<u8>, String> {
    idb(device, &["screenshot", "-"])
}
