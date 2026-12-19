//! `wf ci preflight`: the first job of a CI run, which stops the run in seconds, with one verdict naming what is wrong and what to do,
//! when anything the run needs from start to finish is not live and valid: a clean workspace, the pinned toolchain, the environment,
//! the secrets, the build cache (links resolve, a probe object is written and read back), the ledger database, the services the run
//! deploys through and reads from, and the GitHub token. Found at minute zero, none of them
//! costs a run that discovers it at minute twenty (a refused cache write once cost every job of a run its cache).
use crate::infrastructure::ci_comment::{json_of, send, var, Env};
use blob_cache::stores::ConfigError;
use blob_cache::Stores;
use blob_cache::domain::{Budget, Kind};
use blob_cache::{Cache, Writes};
use serde_json::{json, Value};
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["skip"], flags: &[], positional: Positional::None, ..Spec::NONE };
const HEALTH_TIMEOUT: Duration = Duration::from_secs(8);
const MIN_API_CALLS: i64 = 200;

pub struct Check {
    pub name: String,
    /// A failed check that is not required is a warning: the run goes on.
    pub required: bool,
    pub ok: bool,
    pub detail: String,
    pub next: String,
}

fn pass(name: impl Into<String>, detail: impl Into<String>) -> Check {
    Check { name: name.into(), required: true, ok: true, detail: detail.into(), next: String::new() }
}

fn fail(name: impl Into<String>, detail: impl Into<String>, next: impl Into<String>) -> Check {
    Check { name: name.into(), required: true, ok: false, detail: detail.into(), next: next.into() }
}

fn warn(mut check: Check) -> Check {
    check.required = false;
    check
}

/// The workspace has no change the build cache's write guard would refuse.
fn workspace() -> Check {
    let root = wf_kit::root::repo_root();
    let Some(status) = wf_kit::proc::git_out(&root, &["status", "--porcelain=v1", "-uall"]) else { return fail("workspace", "git status failed", "check the checkout") };
    let files: Vec<&str> = status.lines().map(|l| l.get(3..).unwrap_or(l)).collect();
    if files.is_empty() {
        return pass("workspace", "clean");
    }
    fail("workspace", format!("{} file(s) differ from the commit: {}", files.len(), files.iter().take(5).copied().collect::<Vec<_>>().join(", ")), "git clean -fd in the checkout (the build cache refuses writes from a dirty tree)")
}

fn toolchain() -> Check {
    let pins = wf_bucket::pins::pins(&wf_kit::root::repo_root());
    let wrong: Vec<String> = pins.iter().filter(|p| !p.ok()).map(|p| format!("{} {} (pinned {})", p.tool, if p.actual.is_empty() { "missing" } else { &p.actual }, p.pinned)).collect();
    if wrong.is_empty() { pass("toolchain", format!("{} pinned tools match", pins.len())) } else { fail("toolchain", wrong.join(", "), "install the versions mise.toml pins: Nx hashes them, so other versions never share a cache entry") }
}

fn environment(env: &[&str]) -> Check {
    let missing: Vec<&&str> = env.iter().filter(|k| var(k).is_none()).collect();
    if missing.is_empty() { pass("env", format!("{} variables set", env.len())) } else { fail("env", format!("not set: {}", missing.iter().map(|k| **k).collect::<Vec<_>>().join(", ")), "the workflow's env block names them") }
}

fn secrets() -> Check {
    match secrets::verify_for("ci", &[]) {
        Ok(()) => pass("secrets", "every secret of the ci group is present and usable"),
        Err(why) => fail("secrets", why.lines().take(6).collect::<Vec<_>>().join("; "), "wf secret verify --for ci; the vault read token or the secret itself is bad"),
    }
}

/// The build cache's stores resolve, and a probe object is written to every one and read back from each.
fn build_cache() -> Check {
    if var("WF_BLOB_CACHE").as_deref() == Some("off") {
        return pass("build-cache", "switched off (WF_BLOB_CACHE=off)");
    }
    if let Some(why) = secrets::write_urls_refused() {
        return read_only_build_cache(&why);
    }
    let stores = match wf_bucket::cache::open_stores(true) {
        Ok(Some(stores)) => stores,
        Ok(None) => return pass("build-cache", "no store declared (every entry of the store list is disabled): the run has no shared cache"),
        Err(error) => return unresolved(error),
    };
    let Some(stores) = reachable(stores) else { return pass("build-cache", "every declared store needs a sign-in this job does not have") };
    let cache = Cache::open(stores.clone(), Budget::committed().clone(), Writes::Allowed);
    let name = format!("preflight-{}", var("GITHUB_RUN_ID").unwrap_or_else(|| "local".into()));
    let Ok(key) = cache.key(Kind::Probe, &name) else { return fail("build-cache", "the probe key was refused", "a bug in the cache's key rules") };
    let body = format!("preflight {}", wf_kit::time::now_ms());
    let (mut answered, mut unavailable) = (Vec::new(), Vec::new());
    for (label, store) in stores.members() {
        match store.put(&key, body.as_bytes(), false).and_then(|_| store.get(&key)) {
            Ok(Some(back)) if back == body.as_bytes() => answered.push(label.to_string()),
            Ok(_) => unavailable.push(format!("store {label}: the probe was written but not read back as written")),
            Err(why) => unavailable.push(format!("store {label}: {why}")),
        }
    }
    if answered.is_empty() {
        return fail("build-cache", format!("no store took the probe: {}", unavailable.join("; ")), "every store's credential is expired or revoked, or none is reachable: fix one, or disable the stores in the list with a leading -");
    }
    if unavailable.is_empty() {
        return pass("build-cache", format!("a probe object was written and read back on {} store(s): {}", answered.len(), answered.join(", ")));
    }
    // The cache serves from the stores that answer, so one capped or revoked store is a warning to fix, never a red run.
    warn(fail("build-cache", format!("{} of {} stores answered ({}); unavailable: {}", answered.len(), answered.len() + unavailable.len(), answered.join(", "), unavailable.join("; ")), "the named store's credential is expired, revoked or over its provider's cap; the run uses the others"))
}

/// The stores a probe can reach: an `azure://` entry is signed with the `az` CLI, which only the jobs that log in have, so the plan job leaves it out
/// (the shards that use it sign in first). `None` when nothing is left.
fn reachable(stores: Stores) -> Option<Stores> {
    let signed_in = std::process::Command::new("az").args(["account", "get-access-token", "--resource", "https://storage.azure.com/", "--only-show-errors"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
    let stores = if signed_in { stores } else { stores.without("azure://") };
    (!stores.is_empty()).then_some(stores)
}

fn unresolved(error: ConfigError) -> Check {
    match error {
        ConfigError::Missing(keys) => fail("build-cache", format!("{} in the environment or the vault", ConfigError::Missing(keys)), "wf secret get BUILD_CACHE_READ_STORES BUILD_CACHE_WRITE_STORES (or the legacy BUILD_CACHE_*_PAR_URL); mint a new link if it expired"),
        ConfigError::Invalid(why) => fail("build-cache", why, "fix the store list (wf cache --help names the syntax); a store is declared and required, or written with a leading -"),
    }
}

/// An event that may not resolve the write side reads only, so the probe is a read of an object that need not exist.
fn read_only_build_cache(why: &str) -> Check {
    let stores: Stores = match wf_bucket::cache::open_stores(false) {
        Ok(Some(stores)) => stores,
        Ok(None) => return pass("build-cache", "no store declared (every entry of the store list is disabled): the run has no shared cache"),
        Err(error) => return unresolved(error),
    };
    let Some(stores) = reachable(stores) else { return pass("build-cache", "every declared store needs a sign-in this job does not have") };
    let cache = Cache::open(stores.clone(), Budget::committed().clone(), Writes::ReadOnly(why.to_string()));
    let Ok(key) = cache.key(Kind::Probe, "preflight-read") else { return fail("build-cache", "the probe key was refused", "a bug in the cache's key rules") };
    let (mut answered, mut unavailable) = (0, Vec::new());
    for (label, store) in stores.members() {
        match store.get(&key) {
            Ok(_) => answered += 1,
            Err(e) => unavailable.push(format!("store {label}: {e}")),
        }
    }
    if answered == 0 {
        return fail("build-cache", format!("no store answered: {}", unavailable.join("; ")), "every store's read credential is expired or revoked, or none is reachable");
    }
    if !unavailable.is_empty() {
        return warn(fail("build-cache", format!("{answered} of {} stores answer; unavailable: {}", stores.len(), unavailable.join("; ")), "the named store's credential is expired, revoked or over its provider's cap; the run uses the others"));
    }
    pass("build-cache", format!("{} store(s) answer; {why}, so nothing was written", stores.len()))
}

fn ledger() -> Check {
    match wf_bucket::state::read_bytes(wf_bucket::ci_store::FILE) {
        Ok(Some(sealed)) => pass("ledger", format!("the shared CI database answers ({} MB sealed)", sealed.len() >> 20)),
        Ok(None) => warn(fail("ledger", "the state ref holds no CI database yet", "the first `ci-report` run writes it: budget checks of tasks are skipped meanwhile")),
        Err(why) => warn(fail("ledger", crate::infrastructure::ci_comment::cut(&why, 200), "the state ref (`refs/wf/state`) is not reachable: budget checks of tasks are skipped meanwhile")),
    }
}

/// `name=url` pairs: what the run reads from or deploys through, over the tailnet (`WF_PREFLIGHT_HEALTH` replaces the defaults).
fn health_targets() -> Vec<(String, String, bool)> {
    if let Some(list) = var("WF_PREFLIGHT_HEALTH") {
        return list.split(',').filter_map(|p| p.split_once('=')).map(|(n, u)| (n.to_string(), u.to_string(), true)).collect();
    }
    vec![
        ("remote-chat-agent".into(), "http://remote-chat-agent-prod:8787/health".to_string(), false),
    ]
}

fn services() -> Vec<Check> {
    let mut out = Vec::new();
    for (name, url, required) in health_targets() {
        let check = match cli_http::Request::get(&url).via(wf_tailnet::tailnet::via()).timeout(HEALTH_TIMEOUT).send() {
            Ok(r) if r.ok() => pass(name.clone(), "answers /health"),
            Ok(r) => fail(name.clone(), format!("answered HTTP {}", r.status), format!("wf vm logs {name}")),
            Err(why) => fail(name.clone(), crate::infrastructure::ci_comment::cut(&why, 200), "the service or the tailnet is down"),
        };
        out.push(if required { check } else { warn(check) });
    }
    out
}

fn github(env: &Env) -> Check {
    let url = format!("{}/rate_limit", env.api);
    match send(env, "GET", &url, None).and_then(|r| json_of(r, "reading the rate limit")) {
        Ok(v) => match v["resources"]["core"]["remaining"].as_i64() {
            Some(left) if left >= MIN_API_CALLS => pass("github", format!("token valid, {left} API calls left")),
            Some(left) => fail("github", format!("{left} API calls left, {MIN_API_CALLS} needed"), "wait for the rate limit window to reset"),
            None => pass("github", "token valid"),
        },
        Err(why) => fail("github", crate::infrastructure::ci_comment::cut(&why, 200), "GITHUB_TOKEN is missing, expired or lacks actions: read"),
    }
}

type Probe<'a> = Box<dyn FnOnce() -> Vec<Check> + Send + 'a>;

fn run_checks(skip: &[&str]) -> Result<Vec<Check>, String> {
    let env = Env::read()?;
    let probes: Vec<(&str, Probe)> = vec![
        ("workspace", Box::new(|| vec![workspace()])),
        ("toolchain", Box::new(|| vec![toolchain()])),
        ("env", Box::new(|| vec![environment(&["GITHUB_TOKEN", "GITHUB_REPOSITORY", "GITHUB_RUN_ID", "GITHUB_SHA"])])),
        ("secrets", Box::new(|| vec![secrets()])),
        ("build-cache", Box::new(|| vec![build_cache()])),
        ("ledger", Box::new(|| vec![ledger()])),
        ("services", Box::new(services)),
        ("github", Box::new(|| vec![github(&env)])),
    ];
    let mut checks: Vec<Check> = Vec::new();
    std::thread::scope(|scope| {
        let handles: Vec<_> = probes.into_iter().filter(|(name, _)| !skip.contains(name)).map(|(name, f)| (name, scope.spawn(f))).collect();
        for (name, handle) in handles {
            checks.extend(handle.join().unwrap_or_else(|_| vec![fail("preflight", format!("the {name} check crashed"), "a bug in wf ci preflight")]));
        }
    });
    Ok(checks)
}

fn block(checks: &[Check]) -> String {
    let rows: String = checks.iter().map(|c| format!("| {} | {} | {}{} |\n", if c.ok { "✅" } else if c.required { "❌" } else { "⚠️" }, c.name, crate::infrastructure::ci_comment::cell(&c.detail), if c.ok || c.next.is_empty() { String::new() } else { format!("<br><sub>{}</sub>", crate::infrastructure::ci_comment::cell(&c.next)) })).collect();
    format!("\n### 🛫 Preflight\n\n| | Check | Result |\n|---|---|---|\n{rows}")
}

/// `wf ci preflight [--skip a,b]`: exit 1 when a required check failed.
pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let skip: Vec<&str> = p.val("skip").map(|s| s.split(',').collect()).unwrap_or_default();
    let checks = match run_checks(&skip) {
        Ok(c) => c,
        Err(why) => {
            println!("{}", json!({ "ok": false, "reason": why }));
            return Some(1);
        }
    };
    let failed: Vec<&Check> = checks.iter().filter(|c| !c.ok && c.required).collect();
    let list: Vec<Value> = checks.iter().map(|c| json!({ "check": c.name.as_str(), "ok": c.ok, "required": c.required, "detail": c.detail, "next": c.next })).collect();
    let report = block(&checks);
    if let Some(path) = var("GITHUB_STEP_SUMMARY") {
        use std::io::Write;
        let _ = std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| writeln!(f, "{report}"));
    }
    println!("{}", json!({ "ok": failed.is_empty(), "failed": failed.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), "checks": list }));
    Some(i32::from(!failed.is_empty()))
}
