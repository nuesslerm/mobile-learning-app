use agent_api_agent::lifecycle::LifecycleEvent;
use agent_api_agent::{code, message, MessageAttachment, Role, ThreadEvent};
use crate::application::checkpoint;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::turns::{Claim, TurnTask};
use crate::domain::neutral::CLI_START_FAILED;
use rca_cli_driver::domain::{Driver, TurnRequest};
use rca_exec_channel::remote::ExecutorChannel;
use std::sync::Arc;

/// A turn that can start: the driver is one this service runs, its workspace has an executor, the thread is free and holds the claim. Nothing is
/// recorded and nothing runs until `launch`; a `Prepared` that is dropped gives the thread back.
pub struct Prepared {
    pub(super) runner: Arc<TurnRunner>,
    pub(super) thread: String,
    pub(super) turn: String,
    pub(super) driver: Driver,
    pub(super) channel: Arc<dyn ExecutorChannel>,
    pub(super) workspace: String,
    pub(super) claim: Claim,
    pub(super) request: TurnRequest,
    /// What the person said, as the log records it.
    pub(super) said: String,
    pub(super) attachments: Vec<MessageAttachment>,
    pub(crate) checkpoint_alias_prefix: Option<String>,
    pub(super) merge: Option<(String, String)>,
}

impl Prepared {
    /// Gives the turn another prompt than the one it was prepared with (a retry learns its prompt from the engine's decision).
    pub(crate) fn say(&mut self, prompt: &str) {
        self.said = prompt.to_string();
        self.request.prompt = with_context(self.merge.as_ref(), prompt);
    }

    /// Tells the CLI where the attachments were staged and keeps their references for message history.
    pub(crate) fn note_files(&mut self, ids: &[String], paths: &[String]) {
        self.attachments = ids.iter().zip(paths).filter_map(|(id, path)| {
            let (_, name) = path.rsplit_once('/')?;
            Some(MessageAttachment { id: id.clone(), name: name.to_string() })
        }).collect();
        self.note_workspace_files(paths);
    }

    pub(crate) fn note_workspace_files(&mut self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let list: String = paths.iter().map(|p| format!("\n- {p}")).collect();
        self.request.prompt = format!("{}\n\nFiles attached to this message, in the workspace:{list}", self.request.prompt);
    }

    pub(crate) fn note_linked_directories(&mut self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let list: String = paths.iter().map(|path| format!("\n- {path}")).collect();
        self.request.prompt = format!(
            "<system_instruction>\nThe user has linked directories to this workspace. You may use them when the user's request involves files outside the primary workspace directory:{list}\n</system_instruction>\n\n{}",
            self.request.prompt
        );
    }

    /// Refuses the turn, naming the CLI, when the workspace's executor reports it missing. An executor that cannot answer the detection is not
    /// taken for one without the CLI: the launch then says why it could not start.
    pub(crate) async fn require_cli(&self) -> Result<(), Refusal> {
        let program = self.driver.program();
        let Ok(answer) = self.channel.call(rca_exec_channel::CLI_DETECT, serde_json::json!({"programs": [program]})).await else { return Ok(()) };
        let Ok(found) = serde_json::from_value::<rca_exec_channel::CliDetectResult>(answer.result) else { return Ok(()) };
        if found.clis.iter().any(|c| c.program == program && c.installed) {
            return Ok(());
        }
        Err(Refusal::new(code::CLI_NOT_INSTALLED, message::cli_not_installed(program, &self.workspace)))
    }

    /// Acknowledges a recorded Claude turn after its checkpoint, before Claude answers its startup handshake.
    pub(crate) async fn launch(self) -> Result<String, Refusal> {
        let Prepared { runner, thread, turn, driver, channel, workspace, claim, request, said, attachments, checkpoint_alias_prefix, merge } = self;
        let recorded = (|| {
            for event in [ThreadEvent::TurnStarted {}, ThreadEvent::MessageDelta { role: Role::User, text: said, attachments }] {
                runner.engine().record(&thread, Some(&turn), event)?;
            }
            if let Some((source, _)) = &merge {
                runner.engine().record_value(&thread, Some(&turn), serde_json::to_value(LifecycleEvent::MergeConsumed { source: source.clone() }).unwrap_or_default())?;
            }
            Ok(())
        })();
        if let Err(refusal) = recorded {
            runner.release_route(&thread);
            return Err(refusal);
        }
        runner.executors().bind(&thread, &workspace);
        let alias = checkpoint_alias_prefix.as_ref().map(|prefix| format!("{prefix}-start"));
        let checkpoint = checkpoint::take(runner.executors().as_ref(), &channel, &workspace, &thread, &turn, alias.as_deref()).await;
        let task = TurnTask {
            runner: Arc::clone(&runner), channel, claim, thread: thread.clone(), turn: turn.clone(), driver,
            workspace: workspace.clone(), checkpoint_alias_prefix, start_checkpoint: checkpoint.filter(|_| request.provider_events), provider_completion: None,
        };
        let start = async move {
            if driver == Driver::ClaudeAgent && runner.in_flight().stopping(&task.thread) {
                task.finish(false);
                return;
            }
            let linker = runner.launcher().linker(&task.channel);
            match runner.sessions().turn(&workspace, linker, request).await {
                Ok(events) => {
                    if runner.in_flight().stopping(&task.thread) {
                        runner.sessions().interrupt(&task.thread);
                    }
                    tokio::spawn(task.follow(events));
                }
                Err(message) => {
                    task.record([ThreadEvent::Error { code: CLI_START_FAILED.into(), message }]);
                    task.finish(true);
                }
            }
        };
        if driver == Driver::ClaudeAgent {
            tokio::spawn(start);
        } else {
            start.await;
        }
        Ok(turn)
    }
}

/// The prompt a CLI is given: what the person said, after the context a fork's merge back left for it.
pub(super) fn with_context(merge: Option<&(String, String)>, prompt: &str) -> String {
    match merge {
        Some((source, context)) => format!("Context carried over from the side thread {source}:\n\n{context}\n\n---\n\n{prompt}"),
        None => prompt.to_string(),
    }
}
