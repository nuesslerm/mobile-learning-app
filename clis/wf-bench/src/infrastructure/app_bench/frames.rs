//! The `frames` suite: dropped frames and memory growth of the app running on a local iOS Simulator or Android
//! emulator. Android reads `dumpsys gfxinfo` and `dumpsys meminfo`; iOS records Instruments' Animation Hitches
//! with `xctrace` and reads the app's physical footprint with `vmmap`. The scenario scrolls each route and then
//! opens two routes in turn, so the footprint growth across the cycles is a leak signal.
use super::domain::summarize;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

type Res<T> = Result<T, String>;

#[derive(Debug, Default, PartialEq)]
pub struct Gfx {
    pub total: f64,
    pub janky: f64,
    pub p50: f64,
    pub p90: f64,
    pub p95: f64,
    pub p99: f64,
}

fn number_after(line: &str, key: &str) -> Option<f64> {
    let rest = line.trim().strip_prefix(key)?;
    let digits: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    digits.parse().ok()
}

/// `dumpsys gfxinfo <package>`: the totals and percentiles of the frames rendered since the last `reset`.
pub fn parse_gfxinfo(text: &str) -> Res<Gfx> {
    let mut g = Gfx::default();
    for line in text.lines() {
        for (key, slot) in [
            ("Total frames rendered:", &mut g.total),
            ("Janky frames:", &mut g.janky),
            ("50th percentile:", &mut g.p50),
            ("90th percentile:", &mut g.p90),
            ("95th percentile:", &mut g.p95),
            ("99th percentile:", &mut g.p99),
        ] {
            if let Some(v) = number_after(line, key) {
                *slot = v;
            }
        }
    }
    if g.total == 0.0 {
        return Err("gfxinfo reported no frames: is the app in the foreground and drawing?".into());
    }
    Ok(g)
}

/// `dumpsys meminfo <package>`: the app's total proportional set size in KiB.
pub fn parse_meminfo_pss_kb(text: &str) -> Res<f64> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = number_after(line, "TOTAL PSS:") {
            return Ok(v);
        }
        if let Some(v) = number_after(line, "TOTAL") {
            return Ok(v);
        }
    }
    Err("meminfo has no TOTAL row for the app".into())
}

/// `vmmap -summary <pid>`: `Physical footprint:  123.4M` in bytes.
pub fn parse_footprint_bytes(text: &str) -> Res<f64> {
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("Physical footprint:") {
            let t = rest.trim();
            let (digits, unit) = t.split_at(t.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(t.len()));
            let n: f64 = digits.trim().parse().map_err(|_| format!("unreadable footprint: {t}"))?;
            let scale = match unit.trim().chars().next() {
                Some('K') => 1024.0,
                Some('M') => 1024.0 * 1024.0,
                Some('G') => 1024.0 * 1024.0 * 1024.0,
                _ => 1.0,
            };
            return Ok(n * scale);
        }
    }
    Err("vmmap has no Physical footprint line".into())
}

/// `xctrace export` of the hitches table: every `<duration>` is one hitch in nanoseconds.
pub fn parse_hitch_durations_ms(xml: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<duration") {
        rest = &rest[i..];
        let Some(open_end) = rest.find('>') else { break };
        let after = &rest[open_end + 1..];
        let Some(close) = after.find("</duration>") else { break };
        if let Ok(ns) = after[..close].trim().parse::<f64>() {
            out.push(ns / 1_000_000.0);
        }
        rest = &after[close..];
    }
    out
}

fn sh(program: &str, args: &[&str]) -> Res<String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("cannot run {program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pause(ms: u64) {
    sleep(Duration::from_millis(ms));
}

trait Target {
    fn open(&self, route: &str) -> Res<()>;
    fn swipe(&self, up: bool, ms: u64) -> Res<()>;
    fn begin_frames(&mut self, seconds: u64) -> Res<()>;
    fn end_frames(&mut self, dir: &Path) -> Res<Vec<(&'static str, &'static str, f64)>>;
    fn memory_bytes(&self) -> Res<f64>;
}

struct Android {
    serial: String,
    package: String,
    url: String,
}

impl Android {
    fn adb(&self, args: &[&str]) -> Res<String> {
        let mut full = vec!["-s", self.serial.as_str()];
        full.extend_from_slice(args);
        sh("adb", &full)
    }
}

impl Target for Android {
    fn open(&self, route: &str) -> Res<()> {
        self.adb(&["shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", &format!("{}{route}", self.url)]).map(|_| ())
    }
    fn swipe(&self, up: bool, ms: u64) -> Res<()> {
        let (from, to) = if up { ("1400", "500") } else { ("500", "1400") };
        self.adb(&["shell", "input", "swipe", "540", from, "540", to, &ms.to_string()]).map(|_| ())
    }
    fn begin_frames(&mut self, _seconds: u64) -> Res<()> {
        self.adb(&["shell", "dumpsys", "gfxinfo", &self.package, "reset"]).map(|_| ())
    }
    fn end_frames(&mut self, _dir: &Path) -> Res<Vec<(&'static str, &'static str, f64)>> {
        let g = parse_gfxinfo(&self.adb(&["shell", "dumpsys", "gfxinfo", &self.package])?)?;
        Ok(vec![
            ("frames", "frames", g.total),
            ("jankyFrames", "frames", g.janky),
            ("jankyPct", "percent", if g.total > 0.0 { g.janky / g.total * 100.0 } else { 0.0 }),
            ("frameP50Ms", "ms", g.p50),
            ("frameP95Ms", "ms", g.p95),
            ("frameP99Ms", "ms", g.p99),
        ])
    }
    fn memory_bytes(&self) -> Res<f64> {
        Ok(parse_meminfo_pss_kb(&self.adb(&["shell", "dumpsys", "meminfo", &self.package])?)? * 1024.0)
    }
}

struct Ios {
    udid: String,
    app: String,
    url: String,
    recording: Option<std::process::Child>,
}

impl Target for Ios {
    fn open(&self, route: &str) -> Res<()> {
        sh("wf", &["ios", "open-link", &format!("{}{route}", self.url), "--device", &self.udid]).map(|_| ())
    }
    fn swipe(&self, up: bool, ms: u64) -> Res<()> {
        let (from, to) = if up { ("50%,75%", "50%,25%") } else { ("50%,25%", "50%,75%") };
        sh("wf", &["ios", "swipe", from, to, "--duration", &ms.to_string(), "--device", &self.udid]).map(|_| ())
    }
    fn begin_frames(&mut self, seconds: u64) -> Res<()> {
        let trace = std::env::temp_dir().join(format!("wf-frames-{}.trace", std::process::id()));
        let _ = std::fs::remove_dir_all(&trace);
        let child = Command::new("xcrun")
            .args(["xctrace", "record", "--template", "Animation Hitches", "--device", &self.udid, "--attach", &self.app])
            .args(["--time-limit", &format!("{seconds}s"), "--output"])
            .arg(&trace)
            .args(["--no-prompt"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run xctrace: {e}"))?;
        self.recording = Some(child);
        pause(3000);
        Ok(())
    }
    fn end_frames(&mut self, _dir: &Path) -> Res<Vec<(&'static str, &'static str, f64)>> {
        let mut child = self.recording.take().ok_or("no recording is running")?;
        child.wait().map_err(|e| e.to_string())?;
        let trace = std::env::temp_dir().join(format!("wf-frames-{}.trace", std::process::id()));
        let trace_arg = trace.display().to_string();
        let xml = sh("xcrun", &["xctrace", "export", "--input", &trace_arg, "--xpath", "/trace-toc/run/data/table[@schema=\"hitches\"]"])?;
        let hitches = parse_hitch_durations_ms(&xml);
        let _ = std::fs::remove_dir_all(&trace);
        Ok(vec![
            ("hitches", "count", hitches.len() as f64),
            ("hitchMs", "ms", hitches.iter().sum()),
            ("worstHitchMs", "ms", hitches.iter().cloned().fold(0.0, f64::max)),
        ])
    }
    fn memory_bytes(&self) -> Res<f64> {
        let pid = sh("pgrep", &["-f", &format!("{}.app/{}", self.app, self.app)])?;
        let pid = pid.lines().next().ok_or("the app is not running in the simulator")?.trim().to_string();
        parse_footprint_bytes(&sh("vmmap", &["-summary", &pid])?)
    }
}

fn text<'a>(params: &'a Value, key: &str) -> Res<&'a str> {
    params[key].as_str().ok_or_else(|| format!("frames: set {key} (the scenario, or --{key})"))
}

fn target(params: &Value) -> Res<Box<dyn Target>> {
    let url = text(params, "url")?.to_string();
    match text(params, "platform")? {
        "android" => Ok(Box::new(Android { serial: text(params, "device")?.into(), package: params["android"]["package"].as_str().unwrap_or("host.exp.exponent").into(), url })),
        "ios" => Ok(Box::new(Ios { udid: text(params, "device")?.into(), app: params["ios"]["app"].as_str().unwrap_or("Expo Go").into(), url, recording: None })),
        other => Err(format!("frames: --platform must be ios or android, got {other}")),
    }
}

/// One run: scroll every route while frames are recorded, then cycle two routes and measure the footprint growth.
pub fn run(scenario: &Value, runs: f64, _tmp: &Path) -> Res<Value> {
    let params = &scenario["params"];
    let platform = text(params, "platform")?.to_string();
    let mut values: Vec<(String, String, Vec<f64>)> = Vec::new();
    let mut push = |name: String, unit: &str, v: f64| match values.iter_mut().find(|(n, _, _)| *n == name) {
        Some(s) => s.2.push(v),
        None => values.push((name, unit.to_string(), vec![v])),
    };
    let routes = params["routes"].as_array().ok_or("frames: the scenario lists no routes")?;
    let scrolls = params["scrollsPerRoute"].as_u64().unwrap_or(6);
    let swipe_ms = params["swipeMs"].as_u64().unwrap_or(700);
    let settle = params["settleMs"].as_u64().unwrap_or(1500);
    let cycles = params["loop"]["cycles"].as_u64().unwrap_or(10);
    let warmup = params["loop"]["warmup"].as_u64().unwrap_or(2);
    let (a, b) = (text(&params["loop"], "a")?, text(&params["loop"], "b")?);
    let mut i = 0.0;
    while i < runs {
        let mut t = target(params)?;
        let seconds = routes.len() as u64 * (scrolls * (swipe_ms / 1000 + 2) + settle / 1000 + 2) + 10;
        t.begin_frames(seconds)?;
        for route in routes {
            t.open(route.as_str().ok_or("frames: a route is not a string")?)?;
            pause(settle);
            for n in 0..scrolls {
                t.swipe(n % 2 == 0, swipe_ms)?;
                pause(200);
            }
        }
        let dir = std::env::temp_dir();
        for (name, unit, v) in t.end_frames(&dir)? {
            push(format!("{platform}.{name}"), unit, v);
        }
        let mut after_warmup = 0.0;
        for c in 0..cycles + warmup {
            t.open(a)?;
            pause(settle);
            t.open(b)?;
            pause(settle);
            if c + 1 == warmup {
                after_warmup = t.memory_bytes()?;
            }
        }
        let end = t.memory_bytes()?;
        push(format!("{platform}.loopGrowthBytes"), "bytes", (end - after_warmup).max(0.0));
        push(format!("{platform}.endMemoryBytes"), "bytes", end);
        i += 1.0;
    }
    let mut metrics = Map::new();
    for (name, unit, v) in &values {
        metrics.insert(name.clone(), summarize(unit, v)?);
    }
    Ok(json!({ "suite": "frames", "metrics": Value::Object(metrics), "env": { "platform": platform, "device": params["device"], "url": params["url"] } }))
}
