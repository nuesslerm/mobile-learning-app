//! The `tailscale` CLI side of the listener: the node's own tailnet address (so the operator never hand-sets the tailnet
//! suffix) and the `tailscale serve` route that makes the gate reachable. The container shares the sidecar's NETWORK
//! namespace only, never its filesystem, so the CLI reaches the daemon through an explicitly shared `--socket`.
use std::process::{Command, Stdio};

fn tailscale(socket: Option<&str>, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("tailscale");
    // `--socket` is a GLOBAL flag: it must precede the subcommand.
    if let Some(socket) = socket.filter(|s| !s.is_empty()) {
        command.arg(format!("--socket={socket}"));
    }
    let out = waits::output(command.args(args).stdin(Stdio::null()), std::time::Duration::from_secs(600)).map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() { format!("exit {}", out.status) } else { stderr })
    }
}

/// `https://<this node's DNS name>` from `tailscale status --json`; `None` while the node is not up.
pub fn resolve_base_url(socket: Option<&str>) -> Option<String> {
    let status: serde_json::Value = serde_json::from_str(&tailscale(socket, &["status", "--json"]).ok()?).ok()?;
    let dns = status["Self"]["DNSName"].as_str()?.trim_end_matches('.');
    (!dns.is_empty()).then(|| format!("https://{dns}"))
}

/// Binds the HTTPS route of `port` to `backend`. Loud on failure: a listener whose link leads nowhere must not look healthy.
pub fn bind_route(socket: Option<&str>, port: u16, backend: &str) -> Result<(), String> {
    tailscale(socket, &["serve", "--bg", &format!("--https={port}"), backend]).map(|_| ()).map_err(|e| format!("tailscale serve bind failed: {e}"))
}

pub fn unbind_route(socket: Option<&str>, port: u16) -> Result<(), String> {
    tailscale(socket, &["serve", &format!("--https={port}"), "off"]).map(|_| ())
}

/// Leaves `note` as the answer to everything on `port`. Tailscale says it itself, so it outlives this process.
pub fn leave_note(socket: Option<&str>, port: u16, note: &str) -> Result<(), String> {
    bind_route(socket, port, &format!("text:{note}"))
}

/// Closes every route an earlier run left with `note`.
pub fn clear_notes(socket: Option<&str>, note: &str) {
    let status = tailscale(socket, &["serve", "status", "--json"]).ok().and_then(|out| serde_json::from_str::<serde_json::Value>(&out).ok());
    let routes = status.as_ref().and_then(|s| s["Web"].as_object()).into_iter().flatten();
    for (host, _) in routes.filter(|(_, route)| route["Handlers"]["/"]["Text"] == note) {
        if let Some(port) = host.rsplit(':').next().and_then(|port| port.parse().ok()) {
            let _ = unbind_route(socket, port);
        }
    }
}
