//! `wf cache` and the loopback servers that give the build engine and the compiler the shared store. They run where a target runs:
//! `wf ci run`, `wf run` and `wf check --staged` start them, hand their addresses and a per-run token to the child, and stop them when
//! it is done. Whether a run may write is `write_allowed`, the one decision for this machine, the pre-commit gate and CI.
mod admin;
mod compiler_cache;
mod drivers;
mod wrap;

use wf_kit::args::parse_spec;
use wf_kit::proc::git_out;
use blob_cache::stores::{self, ConfigError, BUILD_CACHE};
use blob_cache::Stores;
use blob_cache::domain::{self, Budget, Generation, Kind, Pins, Refusal, WriteFacts};
use blob_cache::domain::Stats;
use blob_cache::{placement, Cache, CompileServer, Put, TargetServer, Writes};
use drivers::Driver;
pub use compiler_cache::{FAILED as COMPILER_FAILED, WRAPPER as COMPILER_WRAPPER};
use crate::infrastructure::ci_metrics::{self, Gauges};
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The providers this process dropped for their hard stop, so the session record can say so.
static STOPPED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn note_stopped(provider: &str) {
    let mut stopped = STOPPED.lock().unwrap_or_else(|e| e.into_inner());
    if !stopped.iter().any(|p| p == provider) {
        stopped.push(provider.to_string());
    }
}

/// Why `open_stores` left no store, when a spending stop is the reason.
fn spending_stop() -> Option<String> {
    let stopped = STOPPED.lock().unwrap_or_else(|e| e.into_inner()).join(", ");
    (!stopped.is_empty()).then(|| format!("{stopped} reached its spending stop"))
}

/// The build cache's stores from the environment, then the vault: `Ok(None)` is no store declared, a run with no shared cache.
pub fn open_stores(write: bool) -> Result<Option<Stores>, ConfigError> {
    let values = secrets::load_values(&stores::keys(&BUILD_CACHE, write));
    Ok(stores::open(&BUILD_CACHE, write, &|key| values.get(key).cloned().flatten(), cli_http::Via::Environment)?.map(placed).filter(|stores| !stores.is_empty()))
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
            Some(costs) => {
                stores = shut_down_when_stopped(stores, placement::stopped(&costs));
                stores = stores.with_usage(&placement::used_from_costs(&costs));
            }
            None => eprintln!("wf: WF_CACHE_USAGE names no readable `wf ci cost` line; the stores are weighed by list price alone"),
        }
    }
    shut_down_when_stopped(stores, published_stops())
}

/// A store in use that reached its hard stop shuts the whole shared cache down for the run: reads and writes never move to the other providers, so one key
/// is never served from two places and a stop cannot push the load onto the next provider. A stop on a provider the run does not use changes nothing.
fn shut_down_when_stopped(stores: Stores, over: Vec<String>) -> Stores {
    let held = stores.providers();
    let hit: Vec<&String> = over.iter().filter(|p| held.contains(&p.as_str())).collect();
    if hit.is_empty() {
        return stores;
    }
    for provider in hit {
        eprintln!("wf: the {provider} cache reached its hard stop this month; the shared cache is off for this run");
        note_stopped(provider);
    }
    stores.without("")
}

/// The providers the budget check published as over their hard stop. Only a hosted run reads them, once per job (a file in the runner's temp dir keeps the answer for half an hour);
/// the shared database not answering, a missing table or a list older than three days stops nothing, and says so.
fn published_stops() -> Vec<String> {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return Vec::new();
    }
    let kept = std::env::var_os("RUNNER_TEMP").map(|dir| Path::new(&dir).join("cache-budget.json"));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Some(saved) = kept.as_ref().and_then(|file| std::fs::read_to_string(file).ok()).and_then(|text| serde_json::from_str::<Value>(&text).ok()) {
        if saved["at"].as_u64().is_some_and(|at| now.saturating_sub(at) < 1800) {
            return saved["over"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_string)).collect();
        }
    }
    let over = crate::infrastructure::ci_store::stopped_providers().unwrap_or_else(|why| {
        eprintln!("wf: the published cache budget is unreadable ({}); no provider is stopped", why.lines().next().unwrap_or_default());
        Vec::new()
    });
    if let Some(file) = kept {
        let _ = std::fs::write(file, json!({"at": now, "over": over}).to_string());
    }
    over
}

/// What counts as a change when the guard asks whether the tree is clean.
#[derive(Clone, Copy)]
pub enum Scope {
    /// Every path git reports: a stage tests the tree as it is.
    Tree,
    /// The pre-commit gate: what is staged is what the commit will hold, so only an unstaged or an untracked file counts.
    Staged,
}

fn facts(root: &Path, scope: Scope) -> WriteFacts {
    let changed = match git_out(root, &["status", "--porcelain=v1", "-uall"]) {
        Some(status) => status
            .lines()
            .filter(|line| matches!(scope, Scope::Tree) || line.as_bytes().get(1).is_some_and(|worktree| *worktree != b' '))
            .map(|line| line.get(3..).unwrap_or(line).to_string())
            .collect(),
        None => vec!["git status failed".to_string()],
    };
    let ancestor = waits::status(Command::new("git")
        .args(["merge-base", "--is-ancestor", "HEAD", "origin/dev"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null()), std::time::Duration::from_secs(300))
        .ok()
        .and_then(|status| match status.code() {
            Some(0) => Some(true),
            Some(1) => Some(false),
            _ => None,
        });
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

/// The shim of one `wf` run: a loopback server answering the build engine from the bucket. It stops with the value and prints the run's stats.
pub struct Shim {
    server: Option<TargetServer>,
    cache: Option<Arc<Cache<Stores>>>,
    compiles: Option<Compiles>,
    disk_compiles: bool,
    started: Instant,
    required_targets: bool,
}

/// Which layers a shim serves.
#[derive(Clone, Copy)]
pub struct Layers {
    pub targets: bool,
    pub compiler: bool,
}

/// The compiler layer of a shim: the server in front of the store, the cache behind it (its own meter, so a compiler's many small calls do
/// not spend the targets' budget) and the compiler cache of this run, which reports its own counts when it stops.
struct Compiles {
    server: CompileServer,
    cache: Arc<Cache<Stores>>,
    compiler: compiler_cache::Server,
}

/// Why the kill switch is on, if it is: the budget file's `enabled` or the `WF_BLOB_CACHE=off` of the environment.
fn switched_off(budget: &Budget) -> Option<&'static str> {
    if !budget.enabled {
        Some("budget.json enabled is false")
    } else if std::env::var("WF_BLOB_CACHE").is_ok_and(|v| v == "off") {
        Some("WF_BLOB_CACHE=off")
    } else {
        None
    }
}

/// A run with no shared cache says so, in a line and a warn event, so a disabled cache is never a quiet cold run.
fn disabled<T>(why: &str) -> Option<T> {
    eprintln!("wf: build cache disabled for this run, {why}; every layer runs cold");
    ci_metrics::event("warn", "cache.shim.disabled", &[("reason", why.to_string())]);
    None
}

impl Shim {
    /// Starts the configured drivers of both layers for this run.
    pub fn start(root: &Path, scope: Scope) -> Result<Option<Shim>, String> {
        Shim::start_with(root, scope, Layers { targets: true, compiler: true })
    }

    /// `start` for the layers a caller names.
    pub fn start_with(root: &Path, scope: Scope, layers: Layers) -> Result<Option<Shim>, String> {
        let drivers = drivers::Drivers::load()?;
        let budget = Budget::committed();
        let blob_targets = layers.targets && drivers.targets == Driver::Blob;
        let blob_compiles = layers.compiler && drivers.compiler == Driver::Blob;
        let shared = if blob_targets || blob_compiles { blob_store(root, scope, budget)? } else { None };
        let disk_compiles = layers.compiler && !(blob_compiles && shared.is_some()) && std::env::var_os("RUSTC_WRAPPER").is_none();
        let mut shim = Shim { server: None, cache: None, compiles: None, disk_compiles, started: Instant::now(), required_targets: blob_targets };
        if let Some((stores, writes)) = shared {
            let cache = Arc::new(Cache::open(stores.with_own_counts(), budget.clone(), writes.clone()));
            healthy(&cache.stats())?;
            let health = Cache::with_generation(stores.with_own_counts(), budget.clone(), writes.clone(), cache.generation());
            probe(&health, &writes)?;
            if blob_compiles {
                shim.compiles = Some(compiles(stores.with_own_counts(), budget, &writes, cache.generation())?);
            }
            if blob_targets {
                shim.server = Some(TargetServer::start(cache.clone()).map_err(|error| format!("the required target cache did not start: {error}"))?);
            }
            shim.cache = Some(cache);
        }
        Ok((shim.server.is_some() || shim.compiles.is_some() || shim.disk_compiles).then_some(shim))
    }

    /// What the child needs to reach both layers, with the loopback kept out of any proxy this machine sets.
    pub(crate) fn env(&self) -> Vec<(&'static str, String)> {
        let proxy_bypass = std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy")).ok();
        let mut env = self.server.as_ref().map(|server| server.env(proxy_bypass.as_deref())).unwrap_or_default();
        if let Some(compiles) = &self.compiles {
            env.extend(compiles.compiler.env());
        } else if self.disk_compiles {
            env.extend(compiler_cache::local_env());
        }
        env
    }
}

/// The shared store of this run, or nothing when it is switched off or past its spending stop: the run is then cold, and says so.
fn blob_store(root: &Path, scope: Scope, budget: &Budget) -> Result<Option<(Stores, Writes)>, String> {
    if let Some(why) = switched_off(budget) {
        return Ok(disabled(why));
    }
    let mut writes = writes_for(root, scope, "shim");
    if let (Writes::Allowed, Some(why)) = (&writes, secrets::write_urls_refused()) {
        writes = Writes::ReadOnly(why);
    }
    match open_stores(matches!(writes, Writes::Allowed)) {
        Ok(Some(stores)) => Ok(Some((stores, writes))),
        Ok(None) => spending_stop().map_or_else(|| Err("required blob cache has no store declared".into()), |why| Ok(disabled(&why))),
        Err(error) => Err(format!("required blob cache configuration failed: {error}")),
    }
}

fn probe(cache: &Cache<Stores>, writes: &Writes) -> Result<(), String> {
    let name = format!("required-{}-{}", std::process::id(), wf_kit::time::now_ms());
    let key = cache.key(Kind::Probe, &name).map_err(|_| "required cache probe key was refused")?;
    if matches!(writes, Writes::Allowed) {
        if !matches!(cache.put(&key, name.as_bytes(), false), Put::Stored | Put::Exists) {
            return Err("required cache could not write its probe".into());
        }
        if cache.fetch(&key).ok().flatten().as_deref() != Some(name.as_bytes()) {
            return Err("required cache could not read back its probe".into());
        }
    } else {
        cache.fetch(&key).map_err(|why| format!("required cache read probe failed: {}", why.as_str()))?;
    }
    healthy(&cache.stats())
}

fn healthy(stats: &Stats) -> Result<(), String> {
    if stats.last_failure.is_some() || stats.degraded.is_some() || stats.dropped_puts > 0
        || stats.seeded.as_ref().is_some_and(|seeded| seeded.present != seeded.checked) {
        Err("required cache failed a store operation or lost a write; see cache statistics".into())
    } else {
        Ok(())
    }
}

/// Which task results the shared store holds, by hash.
pub enum SavedResults {
    Found(BTreeSet<String>),
    /// No shared store serves this run: the kill switch, this machine's own setting or a provider at its spending stop.
    Off(String),
}

/// How many existence questions are open at once.
const ASKING: usize = 48;

/// Asks the shared store for every hash. A store that cannot answer is an error, never an empty answer.
pub fn saved_results(hashes: &[String]) -> Result<SavedResults, String> {
    let budget = Budget::committed();
    if let Some(why) = switched_off(budget) {
        return Ok(SavedResults::Off(why.to_string()));
    }
    if drivers::Drivers::load()?.targets == Driver::Local {
        return Ok(SavedResults::Off("this machine keeps its task results to itself".to_string()));
    }
    let stores = match open_stores(false).map_err(|error| format!("the shared cache is misconfigured: {error}"))? {
        Some(stores) => stores,
        None => return spending_stop().map(SavedResults::Off).ok_or_else(|| "no shared cache store is declared".to_string()),
    };
    // one question per hash, so the limit that keeps a run's downloads small does not apply
    let mut budget = budget.clone();
    budget.requests_per_run = hashes.len() as u64 + 1;
    let cache = Cache::open(stores, budget, Writes::ReadOnly("a lookup".to_string()));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let ask = || -> Result<Vec<&String>, String> {
        let mut found = Vec::new();
        while let Some(hash) = hashes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let key = cache.key(Kind::Targets, hash).map_err(|_| format!("{hash} is no cache key"))?;
            if cache.exists(&key).map_err(|why| format!("the shared cache cannot be asked: {}", why.as_str()))? {
                found.push(hash);
            }
        }
        Ok(found)
    };
    let answers: Vec<Result<Vec<&String>, String>> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..ASKING.min(hashes.len())).map(|_| scope.spawn(ask)).collect();
        workers.into_iter().map(|worker| worker.join().unwrap_or_else(|_| Err("a lookup of the shared cache crashed".to_string()))).collect()
    });
    healthy(&cache.stats())?;
    let mut found = BTreeSet::new();
    for answer in answers {
        found.extend(answer?.into_iter().cloned());
    }
    Ok(SavedResults::Found(found))
}

fn log_session(kind: &str, seconds: f64, store: Value, compiler: Option<compiler_cache::Counts>, webdav: Value, result: &Result<(), String>) {
    ci_metrics::wide_event(if result.is_ok() { "info" } else { "error" }, "cache.session.finished", json!({
        "schemaVersion": 1,
        "kind": kind,
        "outcome": if result.is_ok() { "ok" } else { "error" },
        "reason": result.as_ref().err(),
        "durationMs": (seconds * 1000.0).round(),
        "runId": std::env::var("GITHUB_RUN_ID").ok(),
        "runAttempt": std::env::var("GITHUB_RUN_ATTEMPT").ok().and_then(|value| value.parse::<u32>().ok()),
        "job": std::env::var("WF_CI_JOB_NAME").or_else(|_| std::env::var("GITHUB_JOB")).ok(),
        "commit": std::env::var("GITHUB_SHA").ok(),
        "store": store,
        "stoppedProviders": STOPPED.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        "compiler": compiler.map(|counts| json!({"hits": counts.hits, "misses": counts.misses, "writeErrors": counts.write_errors})),
        "webdav": webdav,
    }));
}

impl Shim {
    pub fn finish(mut self) -> Result<(), String> {
        self.drain()
    }

    fn drain(&mut self) -> Result<(), String> {
        let served_targets = self.server.take().map(TargetServer::stop).is_some();
        let seconds = self.started.elapsed().as_secs_f64();
        let mut gauges = Gauges::new();
        let mut result = Ok(());
        if let Some(cache) = self.cache.take() {
            cache.verify_written();
            let stats = cache.stats();
            let json = stats.to_json();
            crate::infrastructure::cache_runs::record(&json);
            let health = healthy(&stats);
            log_session(if served_targets { "targets" } else { "shared" }, seconds, json, None, Value::Null, &health);
            if self.required_targets { result = health; }
            if served_targets {
                gauges.store("targets", &stats).set("ci.cache.step_seconds", "targets", "run", seconds);
            }
        }
        if let Some(compiles) = self.compiles.take() {
            let stopped = compiles.compiler.stop();
            let served = compiles.server.served();
            let failures = compiles.server.failures();
            compiles.server.stop();
            compiles.cache.verify_written();
            let stats = compiles.cache.stats();
            let mut health = healthy(&stats);
            if failures > 0 { health = Err("required compiler cache refused a request".into()); }
            gauges.store("compiler-store", &stats).set("ci.cache.step_seconds", "compiler", "run", seconds);
            let compiler = match stopped {
                Ok(counts) => {
                    if (counts.hits > 0 || counts.misses > 0) && counts.write_errors == 0 && served.gets == 0 { health = Err("compiler requests bypassed the required shared cache".into()); }
                    if counts.write_errors > 0 { health = Err("required compiler cache lost writes".into()); }
                    for (outcome, n) in [("hit", counts.hits), ("miss", counts.misses), ("write-error", counts.write_errors)] {
                        gauges.set("ci.cache.requests", "compiler", outcome, n as f64);
                    }
                    Some(counts)
                }
                Err(why) => {
                    health = Err(why);
                    None
                }
            };
            log_session("compiler", seconds, stats.to_json(), compiler, json!({"gets": served.gets, "puts": served.puts, "failures": failures}), &health);
            if health.is_err() {
                result = health;
            }
        }
        gauges.send();
        result
    }
}

impl Drop for Shim {
    fn drop(&mut self) {
        if self.server.is_some() || self.cache.is_some() || self.compiles.is_some() {
            if let Err(why) = self.drain() { wf_kit::wf_err!("wf: {why}"); }
        }
    }
}

pub fn finish(shim: Option<Shim>, child_code: i32) -> i32 {
    if let Some(shim) = shim {
        if let Err(why) = shim.finish() {
            wf_kit::wf_err!("wf: {why}");
            return if child_code == 0 { 1 } else { child_code };
        }
    }
    child_code
}

/// Starts the required compiler cache before any child can compile.
fn compiles(stores: Stores, budget: &Budget, writes: &Writes, generation: Generation) -> Result<Compiles, String> {
    let cache = Arc::new(Cache::with_generation(stores, budget.for_kind_run(Kind::Compiler), writes.clone(), generation));
    let server = CompileServer::start(cache.clone()).map_err(|error| format!("required compiler cache listener failed: {error}"))?;
    let compiler = compiler_cache::Server::start(server.url(), server.token().to_string())?;
    Ok(Compiles { server, cache, compiler })
}

/// The env a run gives the build engine: the shim's, or nothing.
pub fn env_of(shim: &Option<Shim>) -> Vec<(&'static str, String)> {
    shim.as_ref().map(Shim::env).unwrap_or_default()
}

/// `wf cache <verb>`.
pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    match verb.as_str() {
        "status" => admin::status(&parse_spec(rest, &admin::STATUS)?),
        "gc" => admin::gc(&parse_spec(rest, &admin::GC)?),
        "purge" => admin::purge(&parse_spec(rest, &admin::PURGE)?),
        "event" => crate::infrastructure::cache_events::run(rest),
        "compiler" => wrap::run(rest),
        _ => None,
    }
}

#[cfg(test)]
mod stop_tests {
    use super::*;

    fn two_providers() -> Stores {
        let list = "s3://a/p?endpoint=https://r2.example&credential=r2,s3://b/p?endpoint=https://b2.example&credential=b2";
        let lookup = move |key: &str| match key {
            "BUILD_CACHE_READ_STORES" => Some(list.to_string()),
            "BLOB_S3_READ_CREDENTIAL_R2" | "BLOB_S3_READ_CREDENTIAL_B2" => Some("id:secret".to_string()),
            _ => None,
        };
        stores::open(&BUILD_CACHE, false, &lookup, cli_http::Via::Direct).unwrap().unwrap()
    }

    #[test]
    fn given_two_providers_when_one_is_over_its_cap_then_no_cache_traffic_is_left() {
        // When the provider in use reached its hard stop
        let after = shut_down_when_stopped(two_providers(), vec!["r2".into()]);
        // Then neither store is used: nothing moves to the other provider
        assert!(after.is_empty());
    }

    #[test]
    fn given_a_stop_on_a_provider_that_is_not_in_the_list_when_applied_then_the_stores_stay() {
        let after = shut_down_when_stopped(two_providers(), vec!["azure".into()]);
        assert_eq!(after.len(), 2);
    }
}
