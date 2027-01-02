//! The `frames` suite: dropped frames and memory growth of the app running on a local iOS Simulator or Android
//! emulator. Android reads `dumpsys gfxinfo` and `dumpsys meminfo`; iOS records Instruments' Animation Hitches
//! with `xctrace` and reads the app's physical footprint from the host kernel. The scenario scrolls each route and then
//! opens two routes in turn, so the footprint growth across the cycles is a leak signal.
use super::domain::summarize;
use super::spans::Spans;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

type Res<T> = Result<T, String>;
pub(super) const TAMIL_REVIEW_VERSION: u32 = 2;
pub(super) const SCREEN_JOURNEY_VERSION: u32 = 1;
pub(super) const SCREEN_JOURNEYS: &[&str] = &[
    "home",
    "leetcode-collection",
    "leetcode-editor",
    "leetcode-settings",
    "tamil-library",
    "tamil-write",
    "coding-agent",
    "dashboards",
    "settings",
];

pub(super) fn journey_version(journey: &str) -> Option<u32> {
    if journey == "tamil-review" {
        Some(TAMIL_REVIEW_VERSION)
    } else if SCREEN_JOURNEYS.contains(&journey) {
        Some(SCREEN_JOURNEY_VERSION)
    } else {
        None
    }
}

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

#[cfg(target_os = "macos")]
fn physical_footprint(pid: i32) -> Res<f64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v2>::uninit();
    // RUSAGE_INFO_V2 writes exactly a rusage_info_v2 on success.
    let result = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) };
    if result != 0 {
        return Err(format!("cannot read physical footprint for pid {pid}: {}", std::io::Error::last_os_error()));
    }
    Ok(unsafe { usage.assume_init() }.ri_phys_footprint as f64)
}

/// CPU time the process has used so far (user + system), in milliseconds.
#[cfg(target_os = "macos")]
#[allow(deprecated)] // libc deprecates mach_timebase_info for mach2; one call is not worth a new dependency
fn cpu_time_ms(pid: i32) -> Res<f64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v2>::uninit();
    // RUSAGE_INFO_V2 writes exactly a rusage_info_v2 on success.
    let result = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) };
    if result != 0 {
        return Err(format!("cannot read CPU time for pid {pid}: {}", std::io::Error::last_os_error()));
    }
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // mach_timebase_info fills the struct; the rusage times are in mach absolute time units, not nanoseconds.
    unsafe { libc::mach_timebase_info(&mut base) };
    let usage = unsafe { usage.assume_init() };
    Ok((usage.ri_user_time + usage.ri_system_time) as f64 * f64::from(base.numer) / f64::from(base.denom) / 1e6)
}

#[cfg(not(target_os = "macos"))]
fn cpu_time_ms(_: i32) -> Res<f64> {
    Err("iOS Simulator CPU time requires macOS".into())
}

#[cfg(not(target_os = "macos"))]
fn physical_footprint(_: i32) -> Res<f64> {
    Err("iOS Simulator footprint requires macOS".into())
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
    let out = waits::output(Command::new(program).args(args), waits::TOOL_DEADLINE).map_err(|e| format!("cannot run {program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pause(ms: u64) {
    waits::pace("the next step of the run", Duration::from_millis(ms));
}

trait Target {
    fn open(&self, route: &str) -> Res<()>;
    fn swipe(&self, up: bool, ms: u64) -> Res<()>;
    fn begin_frames(&mut self, seconds: u64) -> Res<()>;
    fn end_frames(&mut self, dir: &Path) -> Res<Vec<(&'static str, &'static str, f64)>>;
    fn memory_bytes(&self) -> Res<f64>;
    /// CPU time the app process has used so far, in ms; None where the platform has no reading.
    fn cpu_ms(&self) -> Option<f64> {
        None
    }
}

struct Android {
    serial: String,
    package: String,
    url: String,
}

impl Android {
    fn shell(&self, words: &[&str]) -> Res<String> {
        wf_harness::android::shell(&self.serial, words)
    }
}

impl Target for Android {
    fn open(&self, route: &str) -> Res<()> {
        self.shell(&["am", "start", "-a", "android.intent.action.VIEW", "-d", &format!("{}{route}", self.url)]).map(|_| ())
    }
    fn swipe(&self, up: bool, ms: u64) -> Res<()> {
        let (from, to) = if up { ("1400", "500") } else { ("500", "1400") };
        self.shell(&["input", "swipe", "540", from, "540", to, &ms.to_string()]).map(|_| ())
    }
    fn begin_frames(&mut self, _seconds: u64) -> Res<()> {
        self.shell(&["dumpsys", "gfxinfo", &self.package, "reset"]).map(|_| ())
    }
    fn end_frames(&mut self, _dir: &Path) -> Res<Vec<(&'static str, &'static str, f64)>> {
        let g = parse_gfxinfo(&self.shell(&["dumpsys", "gfxinfo", &self.package])?)?;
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
        Ok(parse_meminfo_pss_kb(&self.shell(&["dumpsys", "meminfo", &self.package])?)? * 1024.0)
    }
}

struct Ios {
    udid: String,
    app: String,
    url: String,
    recording: Option<std::process::Child>,
    trace_dir: Option<tempfile::TempDir>,
}

impl Drop for Ios {
    fn drop(&mut self) {
        if let Some(mut recording) = self.recording.take() {
            let _ = recording.kill();
            let _ = recording.wait();
        }
    }
}

impl Ios {
    fn app_pid(&self) -> Res<i32> {
        let process = sh("ps", &["-axo", "pid=,comm="])?;
        let executable = format!("/{}.app/{}", self.app, self.app);
        let device = format!("/{}/data/", self.udid);
        process.lines().find(|line| line.ends_with(&executable) && line.contains(&device))
            .and_then(|line| line.split_whitespace().next())
            .ok_or("Expo Go is not running in the selected simulator")?
            .parse().map_err(|_| "invalid simulator app PID".to_string())
    }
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
        let trace_dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let trace = trace_dir.path().join("frames.trace");
        let child = waits::spawn(Command::new("xcrun")
            .args(["xctrace", "record", "--template", "Animation Hitches", "--device", &self.udid, "--attach", &self.app])
            .args(["--time-limit", &format!("{seconds}s"), "--output"])
            .arg(&trace)
            .args(["--no-prompt"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::inherit()))
            .map_err(|e| format!("cannot run xctrace: {e}"))?;
        self.recording = Some(child);
        self.trace_dir = Some(trace_dir);
        pause(3000);
        Ok(())
    }
    fn end_frames(&mut self, _dir: &Path) -> Res<Vec<(&'static str, &'static str, f64)>> {
        let mut child = self.recording.take().ok_or("no recording is running")?;
        let status = child.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("xctrace record exited with {status}"));
        }
        let trace_dir = self.trace_dir.take().ok_or("no trace directory")?;
        let trace = trace_dir.path().join("frames.trace");
        let trace_arg = trace.display().to_string();
        let xml = sh("xcrun", &["xctrace", "export", "--input", &trace_arg, "--xpath", "/trace-toc/run/data/table[@schema=\"hitches\"]"])?;
        let hitches = parse_hitch_durations_ms(&xml);
        Ok(vec![
            ("hitches", "count", hitches.len() as f64),
            ("hitchMs", "ms", hitches.iter().sum()),
            ("worstHitchMs", "ms", hitches.iter().cloned().fold(0.0, f64::max)),
        ])
    }
    fn memory_bytes(&self) -> Res<f64> {
        physical_footprint(self.app_pid()?)
    }
    fn cpu_ms(&self) -> Option<f64> {
        self.app_pid().and_then(cpu_time_ms).ok()
    }
}

fn text<'a>(params: &'a Value, key: &str) -> Res<&'a str> {
    params[key].as_str().ok_or_else(|| format!("frames: set {key} (the scenario, or --{key})"))
}

fn target(params: &Value) -> Res<Box<dyn Target>> {
    let url = text(params, "url")?.to_string();
    match text(params, "platform")? {
        "android" => Ok(Box::new(Android { serial: text(params, "device")?.into(), package: params["android"]["package"].as_str().unwrap_or("host.exp.exponent").into(), url })),
        "ios" => Ok(Box::new(Ios { udid: text(params, "device")?.into(), app: params["ios"]["app"].as_str().unwrap_or("Expo Go").into(), url, recording: None, trace_dir: None })),
        other => Err(format!("frames: --platform must be ios or android, got {other}")),
    }
}

fn review_phase(params: &Value, journey: &str, phase: &str, recording: Option<&Path>) -> Res<()> {
    let url = format!("base={}", text(params, "url")?.trim_end_matches('/'));
    let phase_arg = format!("phase={phase}");
    let script = if journey == "tamil-review" { "e2e/tamil-review-perf.lua" } else { "e2e/screen-perf.lua" };
    let journey_arg = format!("journey={journey}");
    let mut command = Command::new("wf");
    command.args([text(params, "platform")?, "test", script, "--device", text(params, "device")?, "--env", &url, "--env", &phase_arg]);
    if journey != "tamil-review" {
        command.args(["--env", &journey_arg]);
    }
    command.args(["--speed", "1"]);
    match recording {
        Some(dir) => command.arg("--test-output-dir").arg(dir),
        None => command.arg("--no-record"),
    };
    // CI sets WF_REVIEW_REPORT_DIR so a phase that fails leaves its report and timeout screenshot in the job's artifact
    if recording.is_none() {
        if let Ok(dir) = std::env::var("WF_REVIEW_REPORT_DIR") {
            command.arg("--test-output-dir").arg(Path::new(&dir).join(phase));
        }
    }
    let output = waits::output(command.current_dir(wf_kit::root::repo_root()).env("WF_TEST_PUBLISH", "0"), std::time::Duration::MAX)
        .map_err(|e| format!("cannot run {journey} benchmark phase {phase}: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("{journey} benchmark phase {phase} exited with {}: {}\n{}", output.status, String::from_utf8_lossy(&output.stdout).trim(), String::from_utf8_lossy(&output.stderr).trim()))
    }
}

type FrameMetrics = Vec<(&'static str, &'static str, f64)>;

fn video_frame_metrics(path: &Path) -> Res<FrameMetrics> {
    let path = path.to_str().ok_or("simulator recording path is not UTF-8")?;
    let output = sh("ffprobe", &["-v", "error", "-select_streams", "v:0", "-show_entries", "frame=best_effort_timestamp_time", "-of", "json", path])?;
    let video: Value = serde_json::from_str(&output).map_err(|e| format!("cannot read simulator frame timestamps: {e}"))?;
    let timestamps: Vec<f64> = video["frames"].as_array().into_iter().flatten()
        .filter_map(|row| row["best_effort_timestamp_time"].as_str()?.parse().ok())
        .collect();
    let mut gaps: Vec<f64> = timestamps.windows(2).map(|pair| (pair[1] - pair[0]) * 1000.0).filter(|time| *time > 0.0).collect();
    if gaps.is_empty() {
        return Err("simulator recording has no frame intervals".into());
    }
    gaps.sort_by(f64::total_cmp);
    let p95 = gaps[(gaps.len() * 95).div_ceil(100) - 1];
    Ok(vec![("capturedFrames", "frames", timestamps.len() as f64), ("captureGapP95Ms", "ms", p95)])
}

fn review_sample(params: &Value, journey: &str, target: &mut dyn Target, recording: &Path) -> Res<(FrameMetrics, Vec<f64>)> {
    let settle = params["reviewSettleMs"].as_u64().unwrap_or(600);
    review_phase(params, journey, "prepare", None)?;
    pause(settle);
    let cpu_before = target.cpu_ms();
    let mut frames = if params["platform"] == "ios" {
        review_phase(params, journey, "scroll", Some(recording))?;
        video_frame_metrics(&recording.join("run.mp4"))?
    } else {
        target.begin_frames(15)?;
        review_phase(params, journey, "scroll", None)?;
        target.end_frames(&std::env::temp_dir())?
    };
    if let (Some(before), Some(after)) = (cpu_before, target.cpu_ms()) {
        frames.push(("cpuMs", "ms", after - before));
    }
    let mut memory = Vec::new();
    for cycle in 0..=5 {
        if cycle > 0 {
            review_phase(params, journey, "cycle", None)?;
        }
        pause(settle);
        memory.push(target.memory_bytes()?);
    }
    Ok((frames, memory))
}

fn run_review(params: &Value, journey: &str, version: u32, runs: f64) -> Res<Value> {
    let platform = text(params, "platform")?;
    let cooldown = params["reviewCooldownMs"].as_u64().unwrap_or(2000);
    let mut target = target(params)?;
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let evidence = params["out"].as_str().map(std::path::PathBuf::from).unwrap_or_else(|| temp.path().to_path_buf());
    let evidence = std::path::absolute(evidence).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&evidence).map_err(|e| e.to_string())?;
    if std::fs::read_dir(&evidence).map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("benchmark output directory must be empty: {}", evidence.display()));
    }
    let spans = params["spans"].as_str().map(|port| Spans::start(&evidence, port)).transpose()?;
    review_sample(params, journey, target.as_mut(), &evidence.join("warmup"))?;
    pause(cooldown);
    let mut values: Map<String, Value> = Map::new();
    let mut series: Vec<(&str, &str, Vec<f64>)> = Vec::new();
    let mut memory_samples = Vec::new();
    for run in 0..runs as u32 {
        if run > 0 {
            pause(cooldown);
        }
        let (mut frames, memory) = review_sample(params, journey, target.as_mut(), &evidence.join(format!("sample-{}", run + 1)))?;
        frames.push(("loopGrowthBytes", "bytes", memory[5] - memory[0]));
        for (name, unit, value) in frames {
            match series.iter_mut().find(|(metric, _, _)| *metric == name) {
                Some((_, _, samples)) => samples.push(value),
                None => series.push((name, unit, vec![value])),
            }
        }
        memory_samples.push(memory);
    }
    for (name, unit, samples) in series {
        values.insert(format!("{platform}.{name}"), summarize(unit, &samples)?);
    }
    Ok(json!({
        "suite": "frames",
        "metrics": values,
        "memorySamplesBytes": memory_samples,
        "spans": spans.map(Spans::finish).transpose()?,
        "env": { "platform": platform, "device": params["device"], "url": params["url"], "journey": journey, "journeyVersion": version, "discardedWarmups": 1 }
    }))
}

/// One run: scroll every route while frames are recorded, then cycle two routes and measure the footprint growth.
pub fn run(scenario: &Value, runs: f64, _tmp: &Path) -> Res<Value> {
    let params = &scenario["params"];
    if let Some(journey) = params["journey"].as_str() {
        let version = journey_version(journey).ok_or_else(|| format!("unknown frames journey: {journey}"))?;
        return run_review(params, journey, version, runs);
    }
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
