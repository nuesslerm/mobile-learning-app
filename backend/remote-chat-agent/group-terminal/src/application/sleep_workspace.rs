use super::refusal::Refusal;
use super::sleeps::Sleeps;
use super::terminals::Terminals;
use agent_api_terminal::{SleepResult, SleepingWorkspace, SleptTerminal};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Closes the shells of the workspace and keeps what starts them again; the ones closed before a shell that would not close are kept too.
pub struct SleepWorkspace {
    pub workspace: String,
}

impl Message for SleepWorkspace {
    type Output = SleepResult;
    type Error = Refusal;
}

pub struct SleepWorkspaceHandler {
    terminals: Arc<Terminals>,
    sleeps: Arc<Sleeps>,
}

impl SleepWorkspaceHandler {
    pub fn new(terminals: Arc<Terminals>, sleeps: Arc<Sleeps>) -> Self {
        Self { terminals, sleeps }
    }
}

impl Handler<SleepWorkspace> for SleepWorkspaceHandler {
    async fn handle(&self, SleepWorkspace { workspace }: SleepWorkspace) -> Result<SleepResult, Refusal> {
        let channel = self.terminals.channel(&workspace)?;
        self.terminals.adopt(&workspace).await?;
        let (mut slept, mut failure) = (Vec::new(), None);
        for term in self.terminals.of_workspace(&workspace) {
            let info = term.info();
            if let Err(refusal) = self.terminals.close(channel.as_ref(), &term).await {
                failure = Some(refusal);
                break;
            }
            slept.push(SleptTerminal { terminal: info.terminal, title: info.title, cwd: info.cwd, cols: info.cols, rows: info.rows });
        }
        let mut already = false;
        self.sleeps.edit(|all| {
            let at = all.iter().position(|s| s.workspace == workspace);
            already = at.is_some();
            if slept.is_empty() {
                return false;
            }
            let at = at.unwrap_or_else(|| {
                all.push(SleepingWorkspace { workspace: workspace.clone(), slept_at_ms: self.terminals.clock.now_ms(), terminals: Vec::new() });
                all.len() - 1
            });
            let kept = &mut all[at].terminals;
            kept.retain(|k| !slept.iter().any(|shell| shell.terminal == k.terminal));
            kept.extend(slept.iter().cloned());
            kept.sort_by(|a, b| a.terminal.cmp(&b.terminal));
            true
        })?;
        match failure {
            Some(refusal) => Err(refusal),
            None => Ok(SleepResult { workspace, slept, already }),
        }
    }
}
