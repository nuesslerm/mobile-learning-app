use crate::infrastructure::adapters::forward::{Forward, Gateway};
use super::proxy_verb::{capture_listen, listen_addr, serve_until};
use mimic_proxy_core::domain::host_policy::HostPolicy;
use serde_json::json;
use std::io::Write;
use std::path::Path;
use std::sync::{atomic::AtomicBool, Arc};
use wf_kit::args::Parsed;

use super::{fail, Done};

const NEXT: &str = "wf mimic proxy gateway --help";

pub fn gateway(p: &Parsed) -> Done {
    let (listen, peer) = capture_listen(p)?;
    let peer = peer.ok_or_else(|| fail("--client-ip is required", NEXT))?;
    let recorder = p.val("recorder").ok_or_else(|| fail("--recorder <loopback:port> is required", NEXT)).and_then(listen_addr)?;
    if recorder.port() == 0 || recorder == listen {
        return Err(fail("--recorder needs a fixed loopback port distinct from the gateway", NEXT));
    }
    let replay = p.val("replay").map(listen_addr).transpose()?;
    if replay.is_some_and(|addr| addr.port() == 0 || addr == listen || addr == recorder) {
        return Err(fail("--replay needs its own fixed loopback port", NEXT));
    }
    let approved = p.val("allow-host").unwrap_or_default().split(',').map(str::trim).filter(|host| !host.is_empty()).map(String::from).collect();
    let policy = HostPolicy { approved, refuse_unapproved: false };
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        signal_hook::flag::register(signal, stop.clone()).map_err(|e| fail(e.to_string(), NEXT))?;
    }
    let settings = Gateway { recorder, replay, policy, public_only: !peer.is_loopback(), mode_file: p.val("mode-file").map(Into::into) };
    let proxy = Forward::gateway(listen, peer, settings, stop.clone()).map_err(|e| fail(e.to_string(), NEXT))?;
    let listen = proxy.addr();
    let result = json!({"schema":"mimic-proxy-gateway/1","ok":true,"listen":listen,"recorder":recorder,"warnings":[],"next":NEXT});
    if let Some(ready) = p.val("ready") {
        super::proxy_verb::write_ready(ready, &format!("{result}\n")).map_err(|e| fail(e.to_string(), NEXT))?;
    }
    eprintln!("mimic proxy gateway: listening on {listen}, recorder at {recorder}");
    serve_until(&stop, None, || false, || proxy.live());
    Ok((result, 0))
}

pub fn mode(p: &Parsed) -> Done {
    const HELP: &str = "wf mimic proxy mode --help";
    let mode = p.positional[0].as_str();
    if !matches!(mode, "record" | "replay" | "pass-through") {
        return Err(fail("choose record, replay, or pass-through", HELP));
    }
    let file = Path::new(p.val("mode-file").ok_or_else(|| fail("--mode-file is required", HELP))?);
    let parent = file.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let write = || -> std::io::Result<()> {
        let mut next = tempfile::NamedTempFile::new_in(parent)?;
        writeln!(next, "{mode}")?;
        next.persist(file)?;
        Ok(())
    };
    write().map_err(|e| fail(e.to_string(), HELP))?;
    Ok((json!({"ok":true,"mode":mode,"warnings":[],"next":HELP}), 0))
}
