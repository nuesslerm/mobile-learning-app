use crate::pool::{label, listener_port, user, POOL};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub struct Start {
    pub slot: u32,
    pub app: String,
    pub cdp_port: u16,
    pub timeout: Duration,
}

fn sudo(args: &[&str], input: Option<&str>) -> Result<(), String> {
    let mut child = Command::new("sudo")
        .arg("-n")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let written = input.map_or(Ok(()), |text| {
        child.stdin.take().expect("piped stdin").write_all(text.as_bytes())
    });
    let out = child.wait_with_output().map_err(|error| error.to_string())?;
    if !out.status.success() {
        return Err(format!("sudo {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    written.map_err(|error| error.to_string())
}

fn cdp_up(port: u16) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300)) else { return false };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    if stream.write_all(b"GET /json/version HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").is_err() {
        return false;
    }
    let mut body = String::new();
    if stream.take(64 * 1024).read_to_string(&mut body).is_err() {
        return false;
    }
    let Some((_, body)) = body.split_once("\r\n\r\n") else { return false };
    serde_json::from_str::<Value>(body).ok().is_some_and(|json| json["webSocketDebuggerUrl"].is_string())
}

pub fn validate_slot(slot: u32) -> Result<(), String> {
    if (1..=POOL).contains(&slot) { Ok(()) } else { Err(format!("slot must be 1 to {POOL}")) }
}

fn script(binary: &str, port: u16, name: &str) -> String {
    let binary = binary.replace('\'', "'\\''");
    format!(
        "export HOME=/Users/{name} CONDUCTOR_ISOLATED_TEST_MODE=1 CONDUCTOR_HONEYCOMB_LOGS_DISABLED=true\nexec '{binary}' --remote-debugging-address=127.0.0.1 --remote-debugging-port={port} --user-data-dir=/Users/{name}/run-profile\n"
    )
}

fn cleanup_files(name: &str) -> Result<(), String> {
    sudo(&["-u", name, "-H", "/bin/rm", "-rf", &format!("/Users/{name}/run-profile"), &format!("/Users/{name}/run.sh")], None)
}

pub fn stop(slot: u32) -> Result<(), String> {
    validate_slot(slot)?;
    sudo(&["/bin/launchctl", "bootout", &format!("system/{}", label(slot))], None)?;
    cleanup_files(&user(slot))
}

pub fn start(spec: &Start) -> Result<Value, String> {
    validate_slot(spec.slot)?;
    if spec.cdp_port == 0 || spec.timeout.is_zero() {
        return Err("CDP port and timeout must be positive".into());
    }
    let binary = Path::new(&spec.app).join("Contents/MacOS/Conductor");
    if !binary.is_absolute() || !binary.is_file() {
        return Err("provide a Conductor app bundle at an absolute path".into());
    }
    TcpListener::bind(("127.0.0.1", spec.cdp_port))
        .map_err(|error| format!("CDP port {} is unavailable: {error}", spec.cdp_port))?;
    let name = user(spec.slot);
    let launcher = format!("/Users/{name}/run.sh");
    let script = script(binary.to_str().ok_or("app path must be UTF-8")?, spec.cdp_port, &name);
    sudo(&["-u", &name, "-H", "/bin/sh", "-c", "set -C; umask 077; /bin/cat > \"$1\"", "sh", &launcher], Some(&script))?;

    if let Err(error) = sudo(&["/bin/launchctl", "bootstrap", "system", &format!("/var/db/mimic-run/{}.plist", spec.slot)], None) {
        return match sudo(&["-u", &name, "-H", "/bin/rm", "-f", &launcher], None) {
            Ok(()) => Err(error),
            Err(cleanup) => Err(format!("{error}; could not remove launcher: {cleanup}")),
        };
    }

    let started = Instant::now();
    while started.elapsed() < spec.timeout {
        if cdp_up(spec.cdp_port) {
            return Ok(json!({
                "ok": true, "slot": spec.slot, "user": name, "label": label(spec.slot),
                "cdp": format!("http://127.0.0.1:{}", spec.cdp_port),
                "listener_port": listener_port(spec.slot),
            }));
        }
        sleep(Duration::from_millis(500).min(spec.timeout.saturating_sub(started.elapsed())));
    }
    stop(spec.slot).map_err(|error| format!("CDP timed out and cleanup failed: {error}"))?;
    Err("CDP timed out waiting for the debugging endpoint".into())
}
