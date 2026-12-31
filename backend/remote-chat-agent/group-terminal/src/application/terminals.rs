//! The terminals the service knows, each fed by its pump, and the metadata stream of each workspace.
use super::ports::Clock;
use super::refusal::{refuse, Refusal};
use super::terminal::{lock, Start, Terminal};
use crate::domain::meta::MetaLog;
use agent_api_terminal::{code, Session, Status, TerminalInfo, Written};
use exec_proto::Code;
use exec_pty::{PtyListed, PtyOpened, PTY_CLOSE, PTY_LIST, PTY_OPEN, PTY_WRITE};
use rca_exec_channel::remote::{ExecutorChannel, RemoteError};
use rca_exec_channel::Executors;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The pty's name at the executor: a tag of the workspace, so two workspaces of one executor may use one terminal name.
fn pty_name(workspace: &str, terminal: &str) -> String {
    format!("{}.{terminal}", workspace_tag(workspace))
}

fn workspace_tag(workspace: &str) -> String {
    let hash = workspace.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{:08x}", hash >> 32 ^ hash & 0xffff_ffff)
}

/// What a new shell starts with; `cwd` is a path the executor is given as it is.
#[derive(Default)]
pub(crate) struct Shell {
    pub cwd: Option<String>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
    pub env: Map<String, Value>,
    pub title: Option<String>,
}

pub struct Terminals {
    pub(crate) executors: Arc<dyn Executors>,
    pub(crate) clock: Arc<dyn Clock>,
    known: Mutex<HashMap<(String, String), Arc<Terminal>>>,
    metas: Mutex<HashMap<String, Arc<MetaLog>>>,
}

impl Terminals {
    pub fn new(executors: Arc<dyn Executors>, clock: Arc<dyn Clock>) -> Terminals {
        Terminals { executors, clock, known: Mutex::default(), metas: Mutex::default() }
    }

    pub(crate) fn meta(&self, workspace: &str) -> Arc<MetaLog> {
        lock(&self.metas).entry(workspace.to_string()).or_insert_with(|| Arc::new(MetaLog::new(workspace))).clone()
    }

    pub(crate) fn known(&self, session: &Session) -> Option<Arc<Terminal>> {
        lock(&self.known).get(&(session.workspace.clone(), session.terminal.clone())).cloned()
    }

    pub(crate) fn channel(&self, workspace: &str) -> Result<Arc<dyn ExecutorChannel>, Refusal> {
        self.executors.get(workspace).ok_or_else(|| refuse(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {workspace}")))
    }

    fn register(&self, session: &Session, start: Start) -> Arc<Terminal> {
        let term = Terminal::new(&session.workspace, &session.terminal, &pty_name(&session.workspace, &session.terminal), start, self.meta(&session.workspace), self.clock.clone());
        lock(&self.known).insert((term.workspace.clone(), term.terminal.clone()), term.clone());
        term.spawn_pump(self.executors.clone());
        self.meta(&term.workspace).upsert(&term.info());
        term
    }

    /// The ptys of the workspace's executor that belong to the workspace and that the service does not know yet (a service that restarted
    /// while the executor kept its shells): each becomes a terminal again, its tail refilled from the executor's own.
    pub(crate) async fn adopt(&self, workspace: &str) -> Result<(), Refusal> {
        let listed = self.channel(workspace)?.call(PTY_LIST, json!({})).await?;
        let listed: PtyListed = serde_json::from_value(listed.result).map_err(|e| refuse("BAD_RESULT", format!("the executor's pty list is not the contract's: {e}")))?;
        let prefix = format!("{}.", workspace_tag(workspace));
        for pty in listed.ptys {
            let Some(name) = pty.pty.strip_prefix(&prefix) else { continue };
            let session = Session { workspace: workspace.to_string(), terminal: name.to_string() };
            if self.known(&session).is_some() {
                continue;
            }
            let exited = pty.exited.then_some(pty.exit_code);
            self.register(&session, Start { title: name.to_string(), cwd: pty.cwd, cols: pty.cols, rows: pty.rows, pid: Some(pty.pid), base: pty.base_offset, exited });
        }
        Ok(())
    }

    /// The terminal of `session`, adopted from the executor when the service does not know it.
    pub(crate) async fn find(&self, session: &Session) -> Result<Arc<Terminal>, Refusal> {
        if let Some(term) = self.known(session) {
            return Ok(term);
        }
        self.adopt(&session.workspace).await?;
        self.known(session).ok_or_else(|| refuse(code::UNKNOWN_TERMINAL, format!("no terminal {} in workspace {}", session.terminal, session.workspace)))
    }

    /// A pty opened at the executor for `session` and registered as its terminal.
    pub(crate) async fn spawn(&self, session: &Session, shell: Shell) -> Result<Arc<Terminal>, Refusal> {
        let channel = self.channel(&session.workspace)?;
        let mut args = json!({"pty": pty_name(&session.workspace, &session.terminal)});
        for (key, v) in [("cwd", shell.cwd.map(Value::from)), ("cols", shell.cols.map(Value::from)), ("rows", shell.rows.map(Value::from))] {
            if let Some(v) = v {
                args[key] = v;
            }
        }
        if !shell.env.is_empty() {
            args["env"] = Value::Object(shell.env);
        }
        let opened = channel.call(PTY_OPEN, args).await?;
        let opened: PtyOpened = serde_json::from_value(opened.result).map_err(|e| refuse("BAD_RESULT", format!("the executor's pty is not the contract's: {e}")))?;
        let title = shell.title.unwrap_or_else(|| session.terminal.clone());
        Ok(self.register(session, Start { title, cwd: opened.cwd, cols: opened.cols, rows: opened.rows, pid: Some(opened.pid), base: 0, exited: None }))
    }

    pub(crate) async fn send(&self, term: &Terminal, data: &str) -> Result<Written, Refusal> {
        if term.state().status == Status::Exited {
            return Err(refuse(code::TERMINAL_EXITED, format!("terminal {} has ended", term.terminal)));
        }
        let done = self.channel(&term.workspace)?.call(PTY_WRITE, json!({"pty": term.pty, "data": data})).await?;
        Ok(Written { bytes: done.result["bytes"].as_u64().unwrap_or(data.len() as u64) as usize })
    }

    /// Ends the terminal's shell at the executor, which may have ended already, and then forgets the terminal.
    pub(crate) async fn close(&self, channel: &dyn ExecutorChannel, term: &Terminal) -> Result<(), Refusal> {
        match channel.call(PTY_CLOSE, json!({"pty": term.pty})).await {
            Err(e) if e.code() != Code::NotFound.as_str() => Err(e.into()),
            _ => {
                self.forget(term);
                Ok(())
            }
        }
    }

    /// Makes way for a new shell in the place of one that has ended, whatever the executor says of the old one.
    pub(crate) async fn replace(&self, channel: &dyn ExecutorChannel, ended: &Terminal) {
        let _: Result<_, RemoteError> = channel.call(PTY_CLOSE, json!({"pty": ended.pty})).await;
        self.forget(ended);
    }

    fn forget(&self, term: &Terminal) {
        term.close();
        lock(&self.known).remove(&(term.workspace.clone(), term.terminal.clone()));
    }

    /// The terminals of the workspace by name.
    pub(crate) fn of_workspace(&self, workspace: &str) -> Vec<Arc<Terminal>> {
        let mut terms: Vec<_> = lock(&self.known).values().filter(|t| t.workspace == workspace).cloned().collect();
        terms.sort_by(|a, b| a.terminal.cmp(&b.terminal));
        terms
    }

    pub(crate) fn infos(&self, workspace: &str) -> Vec<TerminalInfo> {
        self.of_workspace(workspace).iter().map(|t| t.info()).collect()
    }
}
