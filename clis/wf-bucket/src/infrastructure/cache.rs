//! `wf cache` and the loopback shim that gives Nx the shared build cache (plan `docs/plans/blob-cache/plan.md`). The shim runs where
//! Nx runs: `wf test run --stage` and `wf check --staged` start it, hand Nx its address and a per-run token, and stop it when Nx
//! is done. Whether a run may write is `write_allowed`, the one decision for the sandbox, the pre-commit gate and CI.
mod admin;
mod azure;
mod drivers;
mod metro;
mod pnpm;
mod wrap;

use wf_kit::args::parse_spec;
use wf_kit::proc::git_out;
use blob_cache::stores::{self, ConfigError, BUILD_CACHE};
use blob_cache::Stores;
use blob_cache::domain::{self, Budget, Generation, Kind, Pins, Refusal, WriteFacts};
use blob_cache::domain::Stats;
use blob_cache::{placement, Cache, NxServer, SccacheServer, Writes};
use crate::infrastructure::ci_metrics::{self, Gauges};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

/// The build cache's stores from the environment, then the vault: `Ok(None)` is no store declared, a run with no shared cache.
pub fn open_stores(write: bool) -> Result<Option<Stores>, ConfigError> {
    let values = secrets::load_values(&stores::keys(&BUILD_CACHE, write));
    Ok(stores::open(&BUILD_CACHE, write, &|key| values.get(key).cloned().flatten(), cli_http::Via::Environment)?.map(placed))
}

/// `WF_CACHE_WRITE_COPIES` sets how many stores a write lands on; `WF_CACHE_USAGE`, a file holding a `wf ci cost` line, weighs the stores
/// with each provider's use this month. Every job of a run must see the same values (or none), or their orders differ and reads cost more.
fn placed(mut stores: Stores) -> Stores {
    if let Ok(text) = std::env::var("WF_CACHE_WRITE_COPIES") {
        match text.trim().parse::<usize>() {
            Ok(copies) if copies > 0 => stores = stores.with_copies(copies),
            _ => eprintln!("wf: WF_CACHE_WRITE_COPIES is not a whole number above 0; the committed writeCopies applies"),
        }
    }
    if let Some(path) = std::env::var_os("WF_CACHE_USAGE").filter(|p| !p.is_empty()) {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let costs = serde_json::from_str::<serde_json::Value>(&text).ok().or_else(|| text.lines().rev().find_map(|line| serde_json::from_str(line).ok()));
        match costs {
            Some(costs) => stores = stores.with_usage(&placement::used_from_costs(&costs)),
            None => eprintln!("wf: WF_CACHE_USAGE names no readable `wf ci cost` line; the stores are weighed by list price alone"),
        }
    }
    stores
}

/// What counts as a change when the guard asks whether the tree is clean.
#[derive(Clone, Copy)]
pub enum Scope {
    /// Every path git reports: a stage tests the tree as it is.
    Tree,
    /// The pre-commit gate: what is staged is what the commit will hold, so only an unstaged or an untracked file counts.
    Staged,
    /// The pre-push gate of a push to `dev`: the tree must be clean, and HEAD is about to be on origin/dev, so it counts as being there.
    Pushed,
}

fn facts(root: &Path, scope: Scope) -> WriteFacts {
    let changed = match git_out(root, &["status", "--porcelain=v1", "-uall"]) {
        Some(status) => status
            .lines()
            .filter(|line| matches!(scope, Scope::Tree | Scope::Pushed) || line.as_bytes().get(1).is_some_and(|worktree| *worktree != b' '))
            .map(|line| line.get(3..).unwrap_or(line).to_string())
            .collect(),
        None => vec!["git status failed".to_string()],
    };
    let ancestor = if matches!(scope, Scope::Pushed) { Some(true) } else { waits::status(Command::new("git")
        .args(["merge-base", "--is-ancestor", "HEAD", "origin/dev"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null()), std::time::Duration::from_secs(300))
        .ok()
        .and_then(|status| match status.code() {
            Some(0) => Some(true),
            Some(1) => Some(false),
            _ => None,
        }) };
    let tools = crate::infrastructure::pins::run_pins(root);
    let tool = |name: &str| tools.iter().find(|p| p.tool == name);
    let pinned = |name: &str| tool(name).map(|p| p.pinned.clone());
    let found = |name: &str| tool(name).map(|p| p.actual.clone()).filter(|version| !version.is_empty());
    WriteFacts { changed, head_on_origin_dev: ancestor, node: found("node"), pnpm: found("pnpm"), pins: Pins { node: pinned("node"), pnpm: pinned("pnpm") } }
}

/// Whether this run may write to the shared cache: a clean checkout of a commit on `origin/dev` (as the local ref knows it, so no
/// fetch) running the node and pnpm `mise.toml` pins. A refusal says why and the run reads only.
fn write_allowed(root: &Path, scope: Scope) -> Result<(), Refusal> {
    domain::write_allowed(&facts(root, scope))
}

/// What this run may write: `write_allowed`, and when it says no, the one line the gate reads and one loud event with the reason and,
/// for a dirty tree, the paths that made it so.
fn writes_for(root: &Path, scope: Scope, step: &str) -> Writes {
    match write_allowed(root, scope) {
        Ok(()) => Writes::Allowed,
        Err(refusal) => {
            eprintln!("wf: build cache reads only for this run, {refusal}");
            let mut fields = vec![("step", step.to_string()), ("reason", refusal.reason().to_string())];
            match &refusal {
                Refusal::Dirty { files } => {
                    fields.push(("changed", files.len().to_string()));
                    fields.push(("paths", files.iter().take(20).cloned().collect::<Vec<_>>().join(";")));
                }
                other => fields.push(("detail", other.to_string())),
            }
            ci_metrics::event("warn", "cache.write.refused", &fields);
            Writes::ReadOnly(refusal.to_string())
        }
    }
}

/// One event for what a run did against the store, and a loud one when writes were wanted and did not land.
pub(crate) fn store_events(kind: &str, stats: &Stats) {
    let failure = |fields: &mut Vec<(&str, String)>| {
        if let Some(failure) = stats.last_failure {
            fields.push(("error_class", failure.class.to_string()));
            fields.push(("error_status", failure.status.map_or_else(String::new, |s| s.to_string())));
        }
    };
    let mut fields = vec![
        ("kind", kind.to_string()),
        ("hits", stats.hits.to_string()),
        ("misses", stats.misses.to_string()),
        ("puts", stats.puts.to_string()),
        ("skipped", stats.skipped.to_string()),
        ("requests", stats.requests.to_string()),
        ("bytes", stats.bytes.to_string()),
        ("degraded", stats.degraded.map_or("no", |d| d.as_str()).to_string()),
    ];
    failure(&mut fields);
    let missing = stats.seeded.is_some_and(|s| s.present < s.checked);
    if let Some(seeded) = stats.seeded {
        fields.push(("seeded_checked", seeded.checked.to_string()));
        fields.push(("seeded_present", seeded.present.to_string()));
    }
    ci_metrics::event(if missing { "warn" } else { "info" }, "cache.run", &fields);
    if stats.dropped_puts > 0 {
        let mut fields = vec![("kind", kind.to_string()), ("dropped", stats.dropped_puts.to_string()), ("quota_exceeded", stats.quota_exceeded.to_string())];
        failure(&mut fields);
        ci_metrics::event("warn", "cache.put.dropped", &fields);
    }
}

/// The shim of one `wf` run: a loopback server answering Nx from the bucket. It stops with the value and prints the run's stats.
pub struct Shim {
    server: Option<NxServer>,
    cache: Option<Arc<Cache<Stores>>>,
    compiles: Option<Compiles>,
    disk_compiles: bool,
    started: Instant,
}

/// Which layers a shim serves.
#[derive(Clone, Copy)]
pub struct Layers {
    pub nx: bool,
    pub sccache: bool,
}

/// The sccache layer of a shim: its WebDAV server, the cache behind it (its own meter, so a compile cache's many small calls do not
/// spend an Nx run's budget) and the port of the sccache server this run owns, which it stops to read the compiler's own counts.
struct Compiles {
    server: SccacheServer,
    cache: Arc<Cache<Stores>>,
    port: u16,
}

/// A free loopback port for the sccache server of this run, so a server left by an earlier run, which would keep that run's endpoint,
/// is never reused.
fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

fn sccache_on_path() -> bool {
    waits::status(Command::new("sccache").arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()), std::time::Duration::from_secs(1800)).is_ok_and(|s| s.success())
}

/// Why the kill switch is on, if it is: the budget file's `enabled` or the `WF_BLOB_CACHE=off` of the environment.
pub(crate) fn switched_off(budget: &Budget) -> Option<&'static str> {
    if !budget.enabled {
        Some("budget.json enabled is false")
    } else if std::env::var("WF_BLOB_CACHE").is_ok_and(|v| v == "off") {
        Some("WF_BLOB_CACHE=off")
    } else {
        None
    }
}

/// A run with no shared cache says so, in a line and a warn event, so a disabled cache is never a quiet cold run.
pub(crate) fn disabled<T>(why: &str) -> Option<T> {
    eprintln!("wf: build cache disabled for this run, {why}; every layer runs cold");
    ci_metrics::event("warn", "cache.shim.disabled", &[("reason", why.to_string())]);
    None
}

impl Shim {
    /// Starts the configured Nx and sccache drivers for this run.
    pub fn start(root: &Path, scope: Scope) -> Option<Shim> {
        Shim::start_with(root, scope, Layers { nx: true, sccache: true })
    }

    /// `start` for the layers a caller names: `wf cache nx -- <cmd>` serves Nx only, `wf cache sccache -- <cmd>` compiles only.
    pub fn start_with(root: &Path, scope: Scope, layers: Layers) -> Option<Shim> {
        let drivers::Drivers { nx, sccache } = match drivers::Drivers::load() {
            Ok(drivers) => drivers,
            Err(why) => return disabled(&why),
        };
        let budget = Budget::committed();
        let disk_compiles = layers.sccache && sccache == drivers::Sccache::Disk
            && std::env::var_os("RUSTC_WRAPPER").is_none() && sccache_on_path();
        let blob_nx = layers.nx && matches!(nx, drivers::Nx::Blob);
        let blob_compiles = layers.sccache && sccache == drivers::Sccache::Blob;
        let mut shim = Shim { server: None, cache: None, compiles: None, disk_compiles, started: Instant::now() };
        if blob_nx || blob_compiles {
            if let Some((stores, writes)) = blob_store(root, scope, budget) {
                let cache = Arc::new(Cache::open(stores.with_own_counts(), budget.clone(), writes.clone()));
                if blob_compiles {
                    shim.compiles = compiles(stores.with_own_counts(), budget, &writes, cache.generation());
                }
                if blob_nx {
                    shim.serve_nx(cache.clone());
                }
                shim.cache = Some(cache);
            }
        }
        if let (true, drivers::Nx::Azure { account, hosted }) = (layers.nx && budget.enabled, nx) {
            match azure::open(root, scope, &account, hosted) {
                Ok((stores, writes)) => {
                    // The Azure namespace has no mutable generation pointer.
                    let cache = Arc::new(Cache::with_generation(stores, budget.clone(), writes, Generation::default()));
                    shim.serve_nx(cache.clone());
                    shim.cache = Some(cache);
                }
                Err(why) => {
                    eprintln!("wf: Azure Nx cache unavailable, {why}; using the local Nx cache");
                    ci_metrics::event("warn", "cache.shim.disabled", &[("reason", why.to_string())]);
                }
            }
        }
        (shim.server.is_some() || shim.compiles.is_some() || shim.disk_compiles).then_some(shim)
    }

    fn serve_nx(&mut self, cache: Arc<Cache<Stores>>) {
        match NxServer::start(cache) {
            Ok(server) => self.server = Some(server),
            Err(error) => eprintln!("wf: build cache not started, {error}"),
        }
    }

    /// What the Nx child needs: the server, its token, and the loopback kept out of the proxy the sandbox sets; and, where sccache runs,
    /// the compiler wrapper and its endpoint (`CARGO_INCREMENTAL=0` because sccache refuses incremental compiles).
    pub(crate) fn env(&self) -> Vec<(&'static str, String)> {
        let proxy_bypass = std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy")).ok();
        let mut env = self.server.as_ref().map(|server| server.env(proxy_bypass.as_deref())).unwrap_or_default();
        if let Some(compiles) = &self.compiles {
            env.extend([
                ("RUSTC_WRAPPER", "sccache".to_string()),
                ("CARGO_INCREMENTAL", "0".to_string()),
                ("SCCACHE_WEBDAV_ENDPOINT", compiles.server.url()),
                ("SCCACHE_WEBDAV_TOKEN", compiles.server.token().to_string()),
                ("SCCACHE_SERVER_PORT", compiles.port.to_string()),
            ]);
        } else if self.disk_compiles {
            env.extend([("RUSTC_WRAPPER", "sccache".to_string()), ("CARGO_INCREMENTAL", "0".to_string())]);
        }
        env
    }
}

fn blob_store(root: &Path, scope: Scope, budget: &Budget) -> Option<(Stores, Writes)> {
    if let Some(why) = switched_off(budget) {
        return disabled(why);
    }
    let mut writes = writes_for(root, scope, "shim");
    if let (Writes::Allowed, Some(why)) = (&writes, secrets::write_urls_refused()) {
        writes = Writes::ReadOnly(why);
    }
    match open_stores(matches!(writes, Writes::Allowed)) {
        Ok(Some(stores)) => Some((stores, writes)),
        Ok(None) => disabled("no store declared"),
        Err(ConfigError::Missing(_)) => disabled("no link"),
        Err(error) => disabled(&format!("the store config is invalid: {error}")),
    }
}

impl Drop for Shim {
    fn drop(&mut self) {
        let nx = self.server.take().map(NxServer::stop).is_some();
        let seconds = self.started.elapsed().as_secs_f64();
        let mut gauges = Gauges::new();
        if let Some(cache) = &self.cache {
            cache.verify_written();
            let stats = cache.stats();
            let json = stats.to_json();
            eprintln!("wf: build cache {json}");
            crate::infrastructure::cache_runs::record(&json);
            if nx {
                store_events("nx", &stats);
                gauges.store("nx", &stats).set("ci.cache.step_seconds", "nx", "run", seconds);
            }
        }
        if let Some(compiles) = self.compiles.take() {
            let counts = stop_sccache(&compiles);
            let served = compiles.server.served();
            compiles.cache.verify_written();
            let stats = compiles.cache.stats();
            eprintln!("wf: compile cache {}", serde_json::json!({ "gets": served.gets, "puts": served.puts, "store": stats.to_json() }));
            compiles.server.stop();
            store_events("sccache", &stats);
            gauges.store("sccache", &stats).set("ci.cache.step_seconds", "sccache", "run", seconds);
            for (result, n) in counts {
                gauges.set("ci.cache.requests", "sccache-compiler", result, n);
            }
        }
        gauges.send();
    }
}

/// The sccache layer, when `sccache` is installed and a port is free; otherwise compiles stay uncached and one line says why.
fn compiles(stores: Stores, budget: &Budget, writes: &Writes, generation: Generation) -> Option<Compiles> {
    if !sccache_on_path() {
        eprintln!("wf: compile cache not used, sccache is not on PATH");
        return None;
    }
    let cache = Arc::new(Cache::with_generation(stores, budget.for_kind_run(Kind::Sccache), writes.clone(), generation));
    let server = SccacheServer::start(cache.clone()).ok()?;
    let compiles = Compiles { server, cache, port: free_port()? };
    start_sccache(&compiles);
    Some(compiles)
}

/// Starts the sccache server before any compile does. Left to the first `sccache rustc` it is started by whichever of a dozen
/// parallel crates asks first, and the others give up after five seconds of refused connections when the VM is busy (12 flow
/// tasks failed at once on 30 Oct); started here, with the same settings, every compile finds it running.
fn start_sccache(compiles: &Compiles) {
    let started = waits::status(Command::new("sccache")
        .arg("--start-server")
        .env("SCCACHE_SERVER_PORT", compiles.port.to_string())
        .env("SCCACHE_WEBDAV_ENDPOINT", compiles.server.url())
        .env("SCCACHE_WEBDAV_TOKEN", compiles.server.token())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null()), std::time::Duration::from_secs(1800));
    if !started.is_ok_and(|status| status.success()) {
        eprintln!("wf: the compile cache server did not start; the first compile will try to");
    }
}

/// Stops the sccache server of this run and prints its own hit and miss counts, the numbers a cold-versus-warm comparison needs.
fn stop_sccache(compiles: &Compiles) -> Vec<(&'static str, f64)> {
    let port = compiles.port.to_string();
    let stats = waits::output(Command::new("sccache").arg("--show-stats").env("SCCACHE_SERVER_PORT", &port).env("SCCACHE_WEBDAV_ENDPOINT", compiles.server.url()).stdin(Stdio::null()), std::time::Duration::from_secs(600));
    let mut counts = Vec::new();
    if let Ok(out) = stats {
        let text = String::from_utf8_lossy(&out.stdout);
        let pick = |label: &str| text.lines().find(|l| l.starts_with(label)).and_then(|l| l.split_whitespace().last()).unwrap_or("0").to_string();
        let (hits, misses, errors) = (pick("Cache hits  "), pick("Cache misses  "), pick("Cache write errors"));
        eprintln!("wf: sccache {}", serde_json::json!({ "hits": hits, "misses": misses, "writeErrors": errors }));
        counts = vec![("hit", hits.parse().unwrap_or(0.0)), ("miss", misses.parse().unwrap_or(0.0)), ("write-error", errors.parse().unwrap_or(0.0))];
    }
    let _ = waits::status(Command::new("sccache").arg("--stop-server").env("SCCACHE_SERVER_PORT", &port).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()), std::time::Duration::from_secs(1800));
    counts
}

/// The env a run gives Nx: the shim's, or nothing.
pub fn env_of(shim: &Option<Shim>) -> Vec<(&'static str, String)> {
    shim.as_ref().map(Shim::env).unwrap_or_default()
}

/// The kind a `restore` or `save` names: its first word that is not an option.
fn kind_of(rest: &[String]) -> Option<&str> {
    rest.iter().map(String::as_str).find(|a| !a.starts_with('-'))
}

/// `wf cache <verb>`.
pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    match verb.as_str() {
        "status" => admin::status(&parse_spec(rest, &admin::STATUS)?),
        "gc" => admin::gc(&parse_spec(rest, &admin::GC)?),
        "purge" => admin::purge(&parse_spec(rest, &admin::PURGE)?),
        "restore" if kind_of(rest) == Some("metro") => metro::restore(&parse_spec(rest, &pnpm::SPEC)?),
        "save" if kind_of(rest) == Some("metro") => metro::save(&parse_spec(rest, &pnpm::SPEC)?),
        "restore" => pnpm::restore(&parse_spec(rest, &pnpm::SPEC)?),
        "save" => pnpm::save(&parse_spec(rest, &pnpm::SPEC)?),
        "event" => crate::infrastructure::cache_events::run(rest),
        "gate" => crate::infrastructure::nx_gate::run(rest),
        "nx" => wrap::run("nx", rest, Layers { nx: true, sccache: false }),
        "sccache" => wrap::run("sccache", rest, Layers { nx: false, sccache: true }),
        _ => None,
    }
}
