//! A browser that runs anywhere, shown to a person for one sign-in: the viewer behind its token gate, served from this
//! process on a port of its own and closed with it. No deployed listener is needed.
use super::desktop::{Config, Launcher};
use super::engine::{Tokens, LINK_TTL_MS};
use super::screen::{Feed, Screen};
use super::{descriptor::safe_url, serve, view};
use serde_json::json;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

/// Half a day: the person it is handed to is usually away from the machine.
pub const LINK_LIFE: Duration = Duration::from_millis(LINK_TTL_MS as u64);
const SIGNED_IN: &str = "Signed in. You can close this page.";

/// A screen a person can open at `link`, a bearer secret, until this is dropped.
pub struct Shown {
    pub link: String,
    route: Option<u16>,
}

impl Shown {
    /// Closes the screen after a sign-in. The link then says so, until the next one is shown.
    pub fn signed_in(mut self) {
        self.route = self.route.filter(|port| serve::leave_note(None, *port, SIGNED_IN).is_err());
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        if let Some(port) = self.route {
            let _ = serve::unbind_route(None, port);
        }
    }
}

/// Shows `screen` to whoever has the link, for at most `open_for`: over the tailnet when this machine is on one, so a phone
/// reaches it, else on this machine alone.
pub fn show(screen: Arc<dyn Screen>, open_for: Duration) -> Result<Shown, String> {
    let gate = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("cannot open the viewer: {e}"))?;
    let port = gate.local_addr().map_err(|e| e.to_string())?.port();
    let tokens = Tokens::default();
    let token = tokens.mint("show", i64::try_from(open_for.as_millis()).unwrap_or(i64::MAX));
    let backend = format!("http://127.0.0.1:{port}");
    let tailnet = serve::resolve_base_url(None);
    if tailnet.is_some() {
        serve::clear_notes(None, SIGNED_IN);
        serve::bind_route(None, port, &backend)?;
    }
    let base = tailnet.as_ref().map_or(backend, |node| format!("{node}:{port}"));
    std::thread::spawn(move || view::serve(gate, Arc::new(Feed::new(screen)), tokens));
    Ok(Shown { link: format!("{base}/?t={token}"), route: tailnet.map(|_| port) })
}

fn failed(error: &str, next: &str) -> i32 {
    println!("{}", json!({ "ok": false, "command": "secret login show", "error": error, "next": next }));
    1
}

/// `wf secret login show --cdp <endpoint> --until <address>`: shows a running browser and waits for the page to get there.
fn run(endpoint: &str, until: &str, minutes: u64) -> Result<(), i32> {
    const OPEN: &str = "give the debugging address of a browser that runs on this machine, as in --cdp http://127.0.0.1:9222";
    cdp::attached::validate_loopback_endpoint(endpoint).map_err(|e| failed(&e, OPEN))?;
    let launcher = Arc::new(Launcher::new(Config { user: String::new(), cdp_endpoint: endpoint.to_string() }));
    launcher.address().map_err(|e| failed(&format!("cannot reach the browser at {endpoint}: {e}"), OPEN))?;
    let open_for = Duration::from_secs(minutes * 60);
    // Claimed before the route exists, so a stopped run closes it too.
    wf_kit::stop::claim();
    let shown = show(launcher.clone(), open_for).map_err(|e| failed(&e, "tailscale status says whether this machine is on the tailnet"))?;
    println!("{}", json!({ "ok": true, "command": "secret login show", "link": shown.link, "minutes": minutes }));
    let ended = waits::wait_until(&format!("the page to be at {until}"), open_for, || {
        if wf_kit::stop::requested() {
            return Some(None);
        }
        launcher.address().ok().filter(|at| at.starts_with(until)).map(Some)
    });
    match ended {
        Ok(Some(at)) => {
            shown.signed_in();
            println!("{}", json!({ "ok": true, "command": "secret login show", "at": safe_url(&at) }));
            Ok(())
        }
        Ok(None) => Err(143),
        Err(missed) => Err(failed(&missed.to_string(), "run it again for a fresh link")),
    }
}

/// The words after `secret login show`.
pub fn command(args: &[String]) -> Option<i32> {
    let p = wf_kit::args::parse_none(args, &["cdp", "until", "minutes"], &[])?;
    let (endpoint, until) = (p.opts.get("cdp")?, p.opts.get("until")?);
    let minutes = p.opts.get("minutes").map_or(Some(LINK_LIFE.as_secs() / 60), |m| m.parse().ok().filter(|m| (1..=LINK_LIFE.as_secs() / 60).contains(m)))?;
    Some(run(endpoint, until, minutes).err().unwrap_or(0))
}
