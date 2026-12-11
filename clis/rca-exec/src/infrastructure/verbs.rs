//! `wf exec serve` (`rca-exec serve`): parse the line, build the local executor, attach it to rca and serve until the channel ends. Every
//! line on stdout is one JSON object (`{ok: true, event: "attached"}` once the channel is open, then `closed`); a failure prints
//! `{ok: false, error, next}` and exits 1, a malformed line exits 2. No verb prompts; the bearer is read from the environment variable
//! `--secret-env` names, never from the command line.
use crate::infrastructure::exec_channel::ExecChannel;
use crate::infrastructure::local_executor::LocalExecutor;
use crate::domain::ToolExecutor;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wf_kit::args::{parse_spec, Parsed, Positional, Spec};

const SERVE: Spec = Spec { values: &["rca-url", "workspace", "executor", "root", "worktree-base", "browse-allow", "secret-env", "reconnect-for", "traffic-dir"], flags: &["reconnect", "git-hooks"], positional: Positional::None, ..Spec::NONE };
const DEFAULT_BEARER_ENV: &str = "CHAT_AGENT_API_SECRET";
/// Hosts a browser page may reach beyond the public internet, as `host:port,host:port` (none by default).
const BROWSER_ALLOW_ENV: &str = "RCA_EXEC_BROWSER_ALLOW";
/// Directories, colon separated, whose files a phone may open from a terminal link beyond the root and the worktree base (none by default: the grant is off).
const ARTIFACT_ALLOW_ENV: &str = "RCA_EXEC_ARTIFACT_ALLOW";
/// How long `--reconnect` keeps trying to reach rca again: a redeploy of rca (pull, up, two verifications) on the VM takes minutes, not seconds.
const DEFAULT_RECONNECT_SECS: u64 = 900;

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    match verb.as_str() {
        "serve" => serve_verb(&parse_spec(rest, &SERVE)?),
        "status" => status(rest),
        "stop" => stop(rest),
        _ => None,
    }
}

pub fn status(args: &[String]) -> Option<i32> {
    serve_lifecycle::LocalService::RCA_EXEC.control("status", args)
}

pub fn stop(args: &[String]) -> Option<i32> {
    serve_lifecycle::LocalService::RCA_EXEC.control("stop", args)
}

/// `rca-exec serve ...`: the binary's own spelling of `exec serve`.
pub fn serve_alone(args: &[String]) -> Option<i32> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", wf_kit::help::text("exec serve")?.replace("wf exec serve", "rca-exec serve"));
        return Some(0);
    }
    serve_verb(&parse_spec(args, &SERVE)?)
}

/// Opens the channel again after it dropped, for the same executor: its ptys and processes go on. Tries with a pause that doubles from 200 ms to 5 s,
/// for `window`; None when rca did not come back in that time.
fn reattach((url, id, workspace, bearer): (&str, Option<&str>, &str, &str), executor: &Arc<dyn ToolExecutor>, window: std::time::Duration, shutdown: &Arc<AtomicBool>, traffic: &Option<Arc<serve_lifecycle::traffic::Traffic>>) -> Option<ExecChannel> {
    let policy = waits::Backoff { first: std::time::Duration::from_millis(200), longest: std::time::Duration::from_secs(5), attempts: attempts_within(window) };
    waits::retry("rca takes the executor back", policy, || {
        if shutdown.load(Ordering::SeqCst) {
            return Ok(None);
        }
        ExecChannel::open_until(url, id, workspace, bearer, executor.clone(), shutdown.clone(), traffic.clone()).map(Some)
    })
    .ok()
    .flatten()
}

/// How many attempts, with a pause doubling from 200 ms to 5 s between them, it takes to try for all of `window`.
fn attempts_within(window: std::time::Duration) -> u32 {
    let (mut spent, mut pause, mut attempts) = (std::time::Duration::ZERO, std::time::Duration::from_millis(200), 1);
    while spent < window {
        spent += pause;
        pause = (pause * 2).min(std::time::Duration::from_secs(5));
        attempts += 1;
    }
    attempts
}

fn failure(error: impl Into<String>, next: &str, extra: Value) -> i32 {
    let error = error.into();
    wf_kit::logfmt::mcp("error", "exec", "wf exec serve failed", &[("error", error.clone())]);
    let mut out = json!({"ok": false, "error": error, "next": next});
    if let (Some(out), Some(extra)) = (out.as_object_mut(), extra.as_object()) {
        out.extend(extra.clone());
    }
    println!("{out}");
    1
}

fn missing(flag: &str) -> i32 {
    println!("{}", json!({"ok": false, "error": format!("--{flag} is required"), "next": "see wf exec serve --help"}));
    2
}

fn serve_verb(p: &Parsed) -> Option<i32> {
    let (Some(url), Some(workspace), Some(root)) = (p.val("rca-url"), p.val("workspace"), p.val("root")) else {
        return Some(missing(["rca-url", "workspace", "root"].iter().find(|f| p.val(f).is_none()).copied().unwrap_or("rca-url")));
    };
    let bearer_env = p.val("secret-env").unwrap_or(DEFAULT_BEARER_ENV);
    let Some(bearer) = std::env::var(bearer_env).ok().filter(|v| !v.is_empty()) else {
        return Some(failure(format!("the environment variable {bearer_env} is empty or unset"), "export the rca service's bearer in that variable (wf secret env) or name another with --secret-env", json!({})));
    };
    let allow: Vec<PathBuf> = p.val("browse-allow").map(|list| list.split(',').filter(|d| !d.is_empty()).map(PathBuf::from).collect()).unwrap_or_default();
    let built = LocalExecutor::new(&PathBuf::from(root)).and_then(|e| match p.val("worktree-base") {
        Some(base) => e.with_worktree_base(&PathBuf::from(base)),
        None => Ok(e),
    });
    let policy = match exec_browser::Policy::parse(&std::env::var(BROWSER_ALLOW_ENV).unwrap_or_default()) {
        Ok(policy) => policy,
        Err(error) => return Some(failure(error, "name the hosts a browser page may reach beyond the public internet as host:port,host:port", json!({}))),
    };
    let artifacts: Vec<PathBuf> = std::env::var(ARTIFACT_ALLOW_ENV).unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(PathBuf::from).collect();
    let executor: Arc<dyn ToolExecutor> = match built.and_then(|e| e.with_browse_allow(&allow)).and_then(|e| e.with_artifact_allow(&artifacts)) {
        Ok(executor) => Arc::new(executor.with_git_hooks(p.flag("git-hooks")).with_skill_home(std::env::var_os("HOME").map(PathBuf::from).as_deref()).with_browser(policy, std::time::Duration::from_millis(exec_browser::IDLE_MS), exec_browser::MAX_PAGES, None)),
        Err(error) => return Some(failure(error, "pass an existing directory as --root; --worktree-base must be a directory outside it and --browse-allow and RCA_EXEC_ARTIFACT_ALLOW existing directories", json!({}))),
    };
    let shutdown = Arc::new(AtomicBool::new(false));
    if let Err(error) = serve_lifecycle::stop_on_signal(&shutdown) {
        return Some(failure(error.to_string(), "check signal handler availability", json!({})));
    }
    let tap = match serve_lifecycle::traffic::open(p.val("traffic-dir").map(std::path::Path::new), "exec-traffic/1") {
        Ok(tap) => tap,
        Err(error) => return Some(failure(error.to_string(), "pass a new private --traffic-dir", json!({}))),
    };
    let traffic = tap.as_ref().map(|tap| tap.traffic.clone());
    let channel = match ExecChannel::open_until(url, p.val("executor"), workspace, &bearer, executor.clone(), shutdown.clone(), traffic.clone()) {
        Ok(channel) => channel,
        Err(error) => return Some(failure(error, "check --rca-url (http://host:port) and that the bearer is the rca service's", json!({}))),
    };
    let mut attached = json!({"ok": true, "event": "attached", "workspace": workspace, "executor": p.val("executor").unwrap_or(workspace), "root": root, "rcaUrl": url});
    if let Some(base) = p.val("worktree-base") {
        attached["worktreeBase"] = json!(base);
    }
    if let Some(tap) = &tap {
        attached["trafficSocket"] = json!(tap.socket);
    }
    println!("{attached}");
    let reconnect = p.flag("reconnect");
    let window = std::time::Duration::from_secs(p.val("reconnect-for").and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_RECONNECT_SECS));
    let mut outcome = channel.wait();
    let mut gave_up = false;
    while reconnect && !shutdown.load(Ordering::SeqCst) && !matches!(outcome, Ok(Some(exec_proto::REPLACED))) {
        match reattach((url, p.val("executor"), workspace, &bearer), &executor, window, &shutdown, &traffic) {
            Some(again) => {
                println!("{}", json!({"ok": true, "event": "reattached", "workspace": workspace}));
                outcome = again.wait();
            }
            None => {
                gave_up = true;
                break;
            }
        }
    }
    if shutdown.load(Ordering::SeqCst) {
        println!("{}", json!({"ok": true, "event": "closed", "closeCode": outcome.ok().flatten()}));
        return Some(0);
    }
    if gave_up {
        return Some(failure(format!("could not reconnect to rca within {}s", window.as_secs()), "restart rca-exec serve once rca is back; its ptys and processes did not survive", json!({"event": "gave_up"})));
    }
    Some(match outcome {
        Ok(Some(exec_proto::REPLACED)) => failure("replaced by a newer executor for this workspace", "stop the other executor of this workspace, or give each one its own --workspace", json!({"closeCode": exec_proto::REPLACED})),
        Ok(code) => {
            println!("{}", json!({"ok": true, "event": "closed", "closeCode": code}));
            0
        }
        Err(error) => failure(error, "restart rca-exec serve; the channel to rca dropped", json!({})),
    })
}
