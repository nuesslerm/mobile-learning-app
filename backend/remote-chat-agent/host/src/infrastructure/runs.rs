//! The ladder's `RunHost` for one run: an attempt is a turn against opencode (or another CLI's turn through it) whose tool calls are folded
//! into events, plus the diff of what the attempt wrote. The cooldown ledger, the run log and the process and file work go through the
//! ports a `HostSetup` carries.

use rca_core::opencode::OpencodeTokens;
use rca_ladder::pool_ledger::Ledger;
use rca_ladder::run::{AttemptMetrics, AttemptOutput, RunHost};
use rca_ladder::store::CooldownStore;
use rca_ladder::subscription::{subscriptions, Route};
use rca_service_log as log;
use rca_service_core::application::ports::thread_turns;
use rca_service_core::application::ports::runs::{AttemptHost, HostSetup, RunHosts};
use rca_service_core::application::ports::thread_turns::{ThreadSlot, ThreadTurns};
use rca_service_core::domain::{clis, models};
use remote_chat_agent_core::application::ports::{Commands, WorkspaceFiles};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Handle;

const DIFF_STAT_TIMEOUT: Duration = Duration::from_secs(10);

/// The `RunHosts` of the service: every run gets a `Host` over the setup's ports.
#[derive(Default)]
pub struct Hosts {
    /// Where an attempt that asks for nothing opencode-specific runs as a thread turn, once the slot is bound.
    threads: Arc<ThreadSlot>,
}

impl Hosts {
    pub fn with_threads(threads: Arc<ThreadSlot>) -> Self {
        Self { threads }
    }
}

impl RunHosts for Hosts {
    fn open<'a>(&self, setup: HostSetup<'a>) -> Box<dyn AttemptHost + 'a> {
        Box::new(Host::new(setup, self.threads.get().cloned()))
    }
}

fn split_model(model: &str) -> Option<(String, String)> {
    let slash = model.find('/').filter(|&i| i >= 1)?;
    Some((model[..slash].to_string(), model[slash + 1..].to_string()))
}

/// Which CLI a model runs on, and what that CLI calls it. The request's pin comes first, then the route of the subscription the model
/// is of; a Claude model named without a provider runs on `claude`, anything else on the default CLI or opencode. `claude` and `codex`
/// serve one provider each and take its model without the provider.
fn cli_for_model(model: &str, pinned: Option<&str>) -> (&'static str, String) {
    let held = subscriptions();
    let provider = split_model(model).map(|(provider, _)| provider);
    let subscription = provider.as_ref().and_then(|p| held.subscriptions.iter().find(|s| s.provider == *p));
    let default = clis::selected(None);
    let cli = match (pinned, subscription, &provider) {
        (Some(pinned), ..) => clis::ALL.iter().map(|(known, _)| *known).find(|known| *known == pinned).unwrap_or("opencode"),
        (None, Some(subscription), _) => match subscription.route {
            Route::Opencode => "opencode",
            Route::Claude => "claude",
            Route::Codex => "codex",
        },
        (None, None, None) if !held.allowed_on(Route::Opencode, model) => "claude",
        (None, None, Some(provider)) if !models::compatible(default, provider) => "opencode",
        _ => default,
    };
    let bare = subscription.filter(|s| cli != "opencode" && s.route != Route::Opencode).and_then(|s| model.strip_prefix(&s.provider)?.strip_prefix('/'));
    (cli, bare.unwrap_or(model).to_string())
}

/// `git diff --stat` of what a run wrote, so a change made through any tool shows up.
async fn diff_stat(commands: &dyn Commands, cwd: &str) -> Option<String> {
    let args = ["-C", cwd, "diff", "--stat"];
    match commands.run("git", &args, None, Some(DIFF_STAT_TIMEOUT)).await {
        Ok(out) => Some(out.stdout.trim().to_string()),
        Err(e) => {
            log::warn!("gitDiffStat.failed", cwd = cwd, err = e.message);
            None
        }
    }
}

struct Host<'a> {
    /// The runtime the blocking run calls back into for its network and process work.
    runtime: &'a Handle,
    commands: &'a dyn Commands,
    fs: &'a dyn WorkspaceFiles,
    prompt: String,
    cwd: String,
    staged: Option<&'a dyn Fn() -> Vec<String>>,
    pinned_cli: Option<String>,
    /// `AGENT_CLI`: the CLI a model of no known provider runs on.
    ledger: Box<dyn CooldownStore>,
    run_log_path: PathBuf,
    /// The diff of each attempt that ran.
    diffs: HashMap<usize, String>,
    last_attempt: Option<usize>,
    session: Option<String>,
    agent: Option<String>,
    variant: Option<String>,
    title: Option<String>,
    attach: Vec<String>,
    command: Option<String>,
    /// The opencode session and the token usage of each attempt that answered.
    sessions: HashMap<usize, String>,
    usages: HashMap<usize, thread_turns::Usage>,
    /// The turn of each attempt as `opencode run --format json` prints it.
    events: HashMap<usize, Vec<Value>>,
    threads: Option<Arc<dyn ThreadTurns>>,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl RunHost for Host<'_> {
    fn now(&mut self) -> i64 {
        now()
    }

    fn read_ledger(&mut self) -> Ledger {
        self.ledger.read()
    }

    fn write_ledger(&mut self, ledger: &Ledger) {
        if let Err(e) = self.ledger.write(ledger) {
            log::warn!("runOnce.poolLedgerWriteFailed", err = e.to_string());
        }
    }

    fn append_run_log(&mut self, entry: &Map<String, Value>) {
        let mut line = Value::Object(entry.clone()).to_string();
        line.push('\n');
        if let Err(e) = self.fs.append(&self.run_log_path, line.as_bytes()) {
            log::warn!("runOnce.runLogAppendFailed", path = self.run_log_path.to_string_lossy(), err = e);
        }
    }

    fn diff_stat(&mut self, _cwd: &str, _touched: &[String]) -> Option<String> {
        self.last_attempt.and_then(|i| self.diffs.get(&i).cloned())
    }

    fn bad_output(&mut self, _text: &str) -> bool {
        false
    }

    fn attempt(&mut self, index: usize, model: &str) -> AttemptOutput {
        self.last_attempt = Some(index);
        let (cli, model) = cli_for_model(model, self.pinned_cli.as_deref());
        let mut text = String::new();
        let mut error = None;
        let opencode_only = self.session.is_some() || self.agent.is_some() || self.variant.is_some() || self.command.is_some() || self.title.is_some();
        match self.threads.clone() {
            Some(_) if opencode_only => error = Some(("crash".to_string(), "session, agent, variant, command and title are not supported: an ask runs as a thread turn".to_string())),
            Some(threads) => {
                let driver = if cli == "claude" { "claudeAgent" } else { cli };
                let prompt = self.turn_prompt();
                match self.runtime.block_on(threads.turn(driver, Some(&model), &prompt)) {
                    Ok(reply) => {
                        text = reply.text;
                        self.sessions.insert(index, reply.thread);
                        if let Some(usage) = reply.usage {
                            self.usages.insert(index, usage);
                        }
                    }
                    Err(failure) => {
                        log::warn!("runOnce.threadTurnFailed", cli = cli, attempt = index, message = failure.message);
                        error = Some((if failure.timeout { "timeout" } else { "crash" }.to_string(), failure.message));
                    }
                }
            }
            None => error = Some(("crash".to_string(), "no executor answers asks: set RCA_ASK_EXECUTOR".to_string())),
        }
        let stat = match self.staged {
            Some(changed) => Some(changed().join("\n")),
            None => self.runtime.block_on(diff_stat(self.commands, &self.cwd)),
        };
        if let Some(stat) = stat.filter(|s| !s.is_empty()) {
            self.diffs.insert(index, stat);
        }
        AttemptOutput { text, tool_events: Vec::new(), structured: true, error }
    }

    fn metrics(&mut self, index: usize) -> Option<AttemptMetrics> {
        let usage = self.usages.get(&index)?;
        Some(metrics_of(usage, self.sessions.get(&index).cloned()))
    }
}

fn metrics_of(usage: &thread_turns::Usage, session: Option<String>) -> AttemptMetrics {
    let n = |v: Option<f64>| v.unwrap_or(0.0);
    let (input, output, reasoning) = (n(usage.input), n(usage.output), n(usage.reasoning));
    let (cache_read, cache_write) = (n(usage.cache_read), n(usage.cache_write));
    AttemptMetrics {
        tokens: Some(OpencodeTokens { input, output, reasoning, cache_read, cache_write, total: input + output + reasoning + cache_read + cache_write }),
        cost: None,
        opencode_session_id: session,
        summary_chars: None,
    }
}

impl<'a> Host<'a> {
    fn new(setup: HostSetup<'a>, threads: Option<Arc<dyn ThreadTurns>>) -> Self {
        Host {
            runtime: setup.runtime,
            commands: setup.commands,
            fs: setup.fs,
            prompt: setup.prompt,
            cwd: setup.cwd,
            staged: setup.staged,
            pinned_cli: setup.pinned_cli,
            ledger: setup.ledger,
            run_log_path: setup.run_log_path,
            diffs: HashMap::new(),
            last_attempt: None,
            session: setup.session,
            agent: setup.agent,
            variant: setup.variant,
            title: setup.title,
            attach: setup.attach,
            command: setup.command,
            sessions: HashMap::new(),
            usages: HashMap::new(),
            events: HashMap::new(),
            threads,
        }
    }

    /// The prompt as the turn gets it. A turn starts in the workspace, so it is told the staged directory its work is in.
    fn turn_prompt(&self) -> String {
        let mut prompt = self.prompt.clone();
        if self.staged.is_some() {
            prompt = format!("Your working directory is {}: every relative path below is in it, and you read and change files only there.\n\n{prompt}", self.cwd);
        }
        if !self.attach.is_empty() {
            let attached: Vec<String> = self.attach.iter().map(|p| format!("- {}", Path::new(&self.cwd).join(p).display())).collect();
            prompt = format!("{prompt}\n\nAttached files:\n{}", attached.join("\n"));
        }
        prompt
    }
}

impl AttemptHost for Host<'_> {
    fn diff(&self, attempt: usize) -> Option<String> {
        self.diffs.get(&attempt).cloned()
    }

    fn session(&self, attempt: usize) -> Option<String> {
        self.sessions.get(&attempt).cloned()
    }

    fn events(&self, attempt: usize) -> Option<Vec<Value>> {
        self.events.get(&attempt).cloned()
    }

    fn usage(&self, attempt: usize) -> Option<thread_turns::Usage> {
        self.usages.get(&attempt).cloned()
    }
}

#[cfg(test)]
mod metrics_tests {
    use super::*;

    #[test]
    fn given_partial_usage_when_converted_then_missing_counts_are_zero_and_total_sums() {
        let usage = thread_turns::Usage { input: Some(10.0), output: Some(5.0), reasoning: None, cache_read: Some(100.0), cache_write: None };
        let m = metrics_of(&usage, Some("s1".into()));
        let t = m.tokens.expect("tokens");
        assert_eq!((t.input, t.output, t.reasoning, t.cache_read, t.cache_write, t.total), (10.0, 5.0, 0.0, 100.0, 0.0, 115.0));
        assert_eq!(m.opencode_session_id.as_deref(), Some("s1"));
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn given_models_of_each_subscription_when_a_cli_is_chosen_then_it_is_the_subscriptions_route_and_gets_the_name_that_cli_takes() {
        let cases = [
            ("minimax/MiniMax-M4", None, ("opencode", "minimax/MiniMax-M4")),
            ("anthropic/claude-haiku-5-5", None, ("claude", "claude-haiku-5-5")),
            ("claude-haiku-5-5", None, ("claude", "claude-haiku-5-5")),
            ("openai/gpt-6-luna", None, ("codex", "gpt-6-luna")),
            ("openai/gpt-6-luna", Some("opencode"), ("opencode", "openai/gpt-6-luna")),
            ("unheld/model", None, ("opencode", "unheld/model")),
        ];
        for (model, pinned, (cli, name)) in cases {
            assert_eq!(cli_for_model(model, pinned), (cli, name.to_string()), "{model}");
        }
    }
}
