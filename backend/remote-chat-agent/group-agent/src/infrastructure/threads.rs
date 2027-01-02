//! The `agent.threads` group (`agent-api-agent`): the methods over the thread engine. `thread.*` read and write the engine's log through
//! its port, `thread.subscribe` follows it, and `turn.start` runs an agent CLI and records what it
//! does as the thread's events.
use agent_api_agent::{self as threads, CreateParams, GetParams, HistoryParams, InterruptParams, ListParams, RenameParams, StartParams, SubscribeParams, TranscriptParams};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use crate::application::ports::staging::AttachmentStaging;
use crate::application::threads::create_thread::{CreateThread, CreateThreadHandler};
use crate::application::threads::follow_thread::{FollowThread, FollowThreadHandler};
use crate::application::threads::interrupt_turn::{InterruptTurn, InterruptTurnHandler};
use crate::application::threads::list_threads::{ListThreads, ListThreadsHandler};
use crate::application::threads::read_history::{ReadHistory, ReadHistoryHandler};
use crate::application::threads::read_thread::{ReadThread, ReadThreadHandler};
use crate::application::threads::read_transcript::{ReadTranscript, ReadTranscriptHandler};
use crate::application::threads::rename_thread::{RenameThread, RenameThreadHandler};
use crate::application::threads::start_turn::{StartTurn, StartTurnHandler};
use rca_agent_core::{Call, Group, Served};
use std::sync::Arc;
use super::answers::{respond, to_value, Answer};
use super::runner::Runner;
use use_case::UseCase;

pub const SERVED: [Served; 9] = [
    Served::service(threads::THREAD_CREATE, &[]),
    Served::service(threads::THREAD_LIST, &[]),
    Served::service(threads::THREAD_GET, &[]),
    Served::service(threads::THREAD_RENAME, &[]),
    Served::service(threads::THREAD_SUBSCRIBE, &[]),
    Served::service(threads::THREAD_HISTORY, &[]),
    Served::service(threads::THREAD_TRANSCRIPT, &[]),
    // Every row that starts a turn takes the checkpoint (`checkpoint::take`); the recorded exchange of this one is the contract's evidence
    Served::cli(threads::TURN_START, &[rca_exec_channel::CLI_DETECT, exec_git::GIT_CHECKPOINT]),
    Served::cli(threads::TURN_INTERRUPT, &[]),
];

pub struct AgentThreadsGroup {
    create_thread: UseCase<CreateThread>,
    follow_thread: UseCase<FollowThread>,
    interrupt_turn: UseCase<InterruptTurn>,
    list_threads: UseCase<ListThreads>,
    read_history: UseCase<ReadHistory>,
    read_thread: UseCase<ReadThread>,
    read_transcript: UseCase<ReadTranscript>,
    rename_thread: UseCase<RenameThread>,
    start_turn: UseCase<StartTurn>,
}

impl AgentThreadsGroup {
    /// The group over a runner the other groups of the thread surface share, so a turn it starts is one they can steer, stop and queue after.
    /// `staging` is the attachments group behind `turn.start`'s `attachments`: each is written into the workspace before the CLI starts.
    pub fn new(runner: Arc<Runner>, staging: Option<Arc<dyn AttachmentStaging>>) -> AgentThreadsGroup {
        let turns = runner.turns();
        AgentThreadsGroup {
            create_thread: UseCase::bind(CreateThreadHandler::new(turns.clone())),
            follow_thread: UseCase::bind(FollowThreadHandler::new(turns.clone())),
            interrupt_turn: UseCase::bind(InterruptTurnHandler::new(turns.clone())),
            list_threads: UseCase::bind(ListThreadsHandler::new(turns.clone())),
            read_history: UseCase::bind(ReadHistoryHandler::new(turns.clone())),
            read_thread: UseCase::bind(ReadThreadHandler::new(turns.clone())),
            read_transcript: UseCase::bind(ReadTranscriptHandler::new(turns.clone())),
            rename_thread: UseCase::bind(RenameThreadHandler::new(turns.clone())),
            start_turn: UseCase::bind(StartTurnHandler::new(turns, staging)),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Answer {
        let params = call.params;
        match call.method.name() {
            "thread.create" => Ok(self.create_thread.run(CreateThread(CreateParams::parse(params)?)).await?.to_result()),
            "thread.list" => {
                ListParams::parse(params)?;
                to_value(&self.list_threads.run(ListThreads).await?)
            }
            "thread.get" => Ok(self.read_thread.run(ReadThread { thread: GetParams::parse(params)?.thread }).await?.to_result()),
            "thread.rename" => Ok(self.rename_thread.run(RenameThread(RenameParams::parse(params)?)).await?.to_result()),
            "thread.subscribe" => {
                let (answer, events) = self.follow_thread.run(FollowThread { params: SubscribeParams::parse(params)?, sink: call.connection.sink() }).await?;
                call.connection.follow(events.topic, events.job);
                to_value(&answer)
            }
            "thread.history" => to_value(&self.read_history.run(ReadHistory(HistoryParams::parse(params)?)).await?),
            "thread.transcript" => to_value(&self.read_transcript.run(ReadTranscript { thread: TranscriptParams::parse(params)?.thread }).await?),
            "turn.start" => to_value(&self.start_turn.run(StartTurn(StartParams::parse(params)?)).await?),
            "turn.interrupt" => to_value(&self.interrupt_turn.run(InterruptTurn(InterruptParams::parse(params)?)).await?),
            other => unreachable!("{other} is no method of agent.threads (SERVED)"),
        }
    }
}

#[async_trait]
impl Group for AgentThreadsGroup {
    fn name(&self) -> GroupName {
        threads::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}
