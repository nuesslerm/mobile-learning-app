//! The compiler cache this repository uses, sccache: its server on a loopback port of this run, the environment a compile needs to go
//! through it, and the counts it reports when it stops.
use std::process::{Command, Stdio};
use std::time::Duration;

pub(super) struct Counts {
    pub hits: u64,
    pub misses: u64,
    pub write_errors: u64,
}

/// The sccache server of one run, which keeps its entries behind `endpoint`. The port is its own, so a server an earlier run left, which
/// would keep that run's endpoint, is never reused.
pub(super) struct Server {
    port: u16,
    endpoint: String,
    token: String,
}

/// What a compile needs to be kept on this machine only: the cache's program around it, and no incremental compiles, which it refuses.
const LOCAL: [(&str, &str); 2] = [("RUSTC_WRAPPER", "sccache"), ("CARGO_INCREMENTAL", "0")];

/// The program every compile goes through.
pub const WRAPPER: &str = LOCAL[0].1;

/// The regular expression of the line it ends a failed compile with.
pub const FAILED: &str = r"\bsccache: error\b";

pub(super) fn local_env() -> Vec<(&'static str, String)> {
    LOCAL.map(|(name, value)| (name, value.to_string())).to_vec()
}

fn installed() -> bool {
    waits::status(Command::new(WRAPPER).arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()), Duration::from_secs(1800)).is_ok_and(|s| s.success())
}

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

impl Server {
    /// Starts it before any compile does. Left to the first compile it is started by whichever of a dozen parallel crates asks first, and
    /// the others give up after five seconds of refused connections when the machine is busy.
    pub fn start(endpoint: String, token: String) -> Result<Server, String> {
        if !installed() {
            return Err("required compiler cache needs sccache on PATH".into());
        }
        let server = Server { port: free_port().ok_or("required compiler cache has no available port")?, endpoint, token };
        let started = waits::status(server.command("--start-server").env("SCCACHE_IDLE_TIMEOUT", "0").stdout(Stdio::null()).stderr(Stdio::null()), Duration::from_secs(1800));
        if !started.is_ok_and(|status| status.success()) {
            let _ = server.stop();
            return Err("required compiler cache server did not start".into());
        }
        Ok(server)
    }

    /// What a compile needs to go through this server.
    pub fn env(&self) -> Vec<(&'static str, String)> {
        let mut env = local_env();
        env.extend(self.own());
        env
    }

    pub fn stop(&self) -> Result<Counts, String> {
        let out = waits::output(&mut self.command("--stop-server"), Duration::from_secs(600)).map_err(|_| "required compiler cache did not report final statistics")?;
        if !out.status.success() {
            return Err("required compiler cache did not stop cleanly".into());
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let pick = |label: &str| text.lines().find(|l| l.starts_with(label)).and_then(|l| l.split_whitespace().last()).and_then(|v| v.parse::<u64>().ok()).ok_or_else(|| format!("required compiler cache did not report {label}"));
        Ok(Counts { hits: pick("Cache hits  ")?, misses: pick("Cache misses  ")?, write_errors: pick("Cache write errors")? })
    }

    fn own(&self) -> [(&'static str, String); 3] {
        [("SCCACHE_WEBDAV_ENDPOINT", self.endpoint.clone()), ("SCCACHE_WEBDAV_TOKEN", self.token.clone()), ("SCCACHE_SERVER_PORT", self.port.to_string())]
    }

    fn command(&self, action: &str) -> Command {
        let mut command = Command::new(WRAPPER);
        command.arg(action).envs(self.own()).stdin(Stdio::null());
        command
    }
}
