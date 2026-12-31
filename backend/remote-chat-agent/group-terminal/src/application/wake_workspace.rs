use super::refusal::Refusal;
use super::sleeps::Sleeps;
use super::terminals::{Shell, Terminals};
use agent_api_terminal::{Session, Status, WakeFailure, WakeResult};
use serde_json::Map;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The cwd a shell starts again in: the one it had when it slept, if it still lies in the workspace's place, else the place's own start.
fn restart_cwd(prefix: Option<&str>, kept: &str) -> Option<String> {
    let inside = |root: &str| kept == root || (kept.starts_with(&format!("{}/", root.trim_end_matches('/'))) && !kept.split('/').any(|part| part == ".."));
    match prefix {
        Some(root) if !inside(root) => Some(root.to_string()),
        _ if kept.is_empty() => prefix.map(str::to_string),
        _ => Some(kept.to_string()),
    }
}

/// Starts each shell of a sleeping workspace again where it was, with its title and size; one that cannot start stays asleep and is named.
pub struct WakeWorkspace {
    pub workspace: String,
}

impl Message for WakeWorkspace {
    type Output = WakeResult;
    type Error = Refusal;
}

pub struct WakeWorkspaceHandler {
    terminals: Arc<Terminals>,
    sleeps: Arc<Sleeps>,
}

impl WakeWorkspaceHandler {
    pub fn new(terminals: Arc<Terminals>, sleeps: Arc<Sleeps>) -> Self {
        Self { terminals, sleeps }
    }
}

impl Handler<WakeWorkspace> for WakeWorkspaceHandler {
    async fn handle(&self, WakeWorkspace { workspace }: WakeWorkspace) -> Result<WakeResult, Refusal> {
        let Some(record) = self.sleeps.all()?.into_iter().find(|s| s.workspace == workspace) else {
            return Ok(WakeResult { workspace, woken: Vec::new(), failed: Vec::new() });
        };
        let channel = self.terminals.channel(&workspace)?;
        self.terminals.adopt(&workspace).await?;
        let prefix = self.terminals.executors.place(&workspace).prefix;
        let (mut woken, mut failed, mut running) = (Vec::new(), Vec::new(), Vec::new());
        for kept in record.terminals {
            let session = Session { workspace: workspace.clone(), terminal: kept.terminal.clone() };
            if let Some(existing) = self.terminals.known(&session) {
                if existing.state().status == Status::Running {
                    running.push(kept.terminal);
                    continue;
                }
                self.terminals.replace(channel.as_ref(), &existing).await;
            }
            let shell = Shell { cwd: restart_cwd(prefix.as_deref(), &kept.cwd), cols: Some(kept.cols), rows: Some(kept.rows), env: Map::new(), title: Some(kept.title) };
            match self.terminals.spawn(&session, shell).await {
                Ok(term) => {
                    running.push(kept.terminal);
                    woken.push(term.info());
                }
                Err(Refusal(code, message)) => failed.push(WakeFailure { terminal: kept.terminal, code, message }),
            }
        }
        self.sleeps.edit(|all| {
            let Some(at) = all.iter().position(|s| s.workspace == workspace) else { return false };
            all[at].terminals.retain(|k| !running.contains(&k.terminal));
            if all[at].terminals.is_empty() {
                all.remove(at);
            }
            true
        })?;
        Ok(WakeResult { workspace, woken, failed })
    }
}

#[cfg(test)]
mod unit {
    use super::restart_cwd;

    #[test]
    fn given_a_kept_cwd_when_a_shell_starts_again_then_it_stays_inside_the_place_and_falls_back_to_the_place_itself() {
        // Given a worktree place and the cwds a shell could have slept in
        let root = Some("/base/wt");
        // Then one inside is kept, one outside, with a dotdot or empty falls back to the place's own start
        assert_eq!(restart_cwd(root, "/base/wt/src").as_deref(), Some("/base/wt/src"));
        assert_eq!(restart_cwd(root, "/base/wt").as_deref(), Some("/base/wt"));
        assert_eq!(restart_cwd(root, "/base/other").as_deref(), Some("/base/wt"));
        assert_eq!(restart_cwd(root, "/base/wt/../x").as_deref(), Some("/base/wt"));
        assert_eq!(restart_cwd(root, "").as_deref(), Some("/base/wt"));
        // And the root place leaves a cwd to the executor's confinement, with none when nothing was kept
        assert_eq!(restart_cwd(None, "/repo/src").as_deref(), Some("/repo/src"));
        assert_eq!(restart_cwd(None, ""), None);
    }
}
