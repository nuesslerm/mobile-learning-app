//! The `agent.lifecycle` group: what happens to a thread beyond its turns.
use crate::application::lifecycle::archive_thread::{ArchiveThread, ArchiveThreadHandler};
use crate::application::lifecycle::delete_thread::{DeleteThread, DeleteThreadHandler};
use crate::application::lifecycle::detach_session::{DetachSession, DetachSessionHandler};
use crate::application::lifecycle::force_stop_turn::{ForceStopTurn, ForceStopTurnHandler};
use crate::application::lifecycle::fork_thread::{ForkThread, ForkThreadHandler};
use crate::application::lifecycle::launch_thread::{LaunchThread, LaunchThreadHandler};
use crate::application::lifecycle::merge_back::{MergeBack, MergeBackHandler};
use crate::application::lifecycle::read_family::{ReadFamily, ReadFamilyHandler};
use crate::application::lifecycle::read_item::{ReadItem, ReadItemHandler};
use crate::application::lifecycle::read_shelf::{ReadShelf, ReadShelfHandler};
use crate::application::lifecycle::retry_turn::{RetryTurn, RetryTurnHandler};
use crate::application::lifecycle::roll_back_thread::{RollBackThread, RollBackThreadHandler};
use crate::application::lifecycle::search_threads::{SearchThreads, SearchThreadsHandler};
use crate::application::lifecycle::settle_thread::{SettleThread, SettleThreadHandler};
use crate::application::lifecycle::stop_workflow::{StopWorkflow, StopWorkflowHandler};
use super::answers::{respond, to_value, Answer};
use super::runner::Runner;
use agent_api_agent::lifecycle::{
    self as api, ArchiveParams, DeleteParams, DetachParams, FamilyParams, ForceStopParams, ForkParams, ItemGetParams, LaunchParams, MergeBackParams, RetryParams, RollbackParams, SearchParams, SettleParams, ShelfParams, WorkflowStopParams,
};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 15] = [
    Served::cli(api::THREAD_LAUNCH, &[]),
    Served::service(api::THREAD_ARCHIVE, &[]),
    Served::service(api::THREAD_DELETE, &[]),
    Served::service(api::THREAD_FORK, &[]),
    Served::service(api::THREAD_SETTLE, &[]),
    Served::service(api::THREAD_SEARCH, &[]),
    Served::service(api::THREAD_FAMILY, &[]),
    Served::cli(api::THREAD_FORCE_STOP, &[]),
    Served::service(api::ITEM_GET, &[]),
    Served::cli(api::WORKFLOW_STOP, &[]),
    Served::service(api::THREAD_MERGE_BACK, &[]),
    Served::service(api::THREAD_ROLLBACK, &[exec_git::GIT_DISCARD]),
    Served::service(api::THREAD_DETACH, &[]),
    Served::cli(api::TURN_RETRY, &[]),
    Served::service(api::THREAD_SHELF, &[]),
];

pub struct AgentLifecycleGroup {
    archive_thread: UseCase<ArchiveThread>,
    delete_thread: UseCase<DeleteThread>,
    detach_session: UseCase<DetachSession>,
    force_stop_turn: UseCase<ForceStopTurn>,
    fork_thread: UseCase<ForkThread>,
    launch_thread: UseCase<LaunchThread>,
    merge_back: UseCase<MergeBack>,
    read_family: UseCase<ReadFamily>,
    read_item: UseCase<ReadItem>,
    read_shelf: UseCase<ReadShelf>,
    retry_turn: UseCase<RetryTurn>,
    roll_back_thread: UseCase<RollBackThread>,
    search_threads: UseCase<SearchThreads>,
    settle_thread: UseCase<SettleThread>,
    stop_workflow: UseCase<StopWorkflow>,
}

impl AgentLifecycleGroup {
    pub fn new(runner: Arc<Runner>) -> AgentLifecycleGroup {
        let runner = runner.turns();
        AgentLifecycleGroup {
            archive_thread: UseCase::bind(ArchiveThreadHandler::new(runner.clone())),
            delete_thread: UseCase::bind(DeleteThreadHandler::new(runner.clone())),
            detach_session: UseCase::bind(DetachSessionHandler::new(runner.clone())),
            force_stop_turn: UseCase::bind(ForceStopTurnHandler::new(runner.clone())),
            fork_thread: UseCase::bind(ForkThreadHandler::new(runner.clone())),
            launch_thread: UseCase::bind(LaunchThreadHandler::new(runner.clone())),
            merge_back: UseCase::bind(MergeBackHandler::new(runner.clone())),
            read_family: UseCase::bind(ReadFamilyHandler::new(runner.clone())),
            read_item: UseCase::bind(ReadItemHandler::new(runner.clone())),
            read_shelf: UseCase::bind(ReadShelfHandler::new(runner.clone())),
            retry_turn: UseCase::bind(RetryTurnHandler::new(runner.clone())),
            roll_back_thread: UseCase::bind(RollBackThreadHandler::new(runner.clone())),
            search_threads: UseCase::bind(SearchThreadsHandler::new(runner.clone())),
            settle_thread: UseCase::bind(SettleThreadHandler::new(runner.clone())),
            stop_workflow: UseCase::bind(StopWorkflowHandler::new(runner.clone())),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Answer {
        let params = call.params;
        match call.method.name() {
            "thread.launch" => to_value(&self.launch_thread.run(LaunchThread(LaunchParams::parse(params)?)).await?),
            "thread.archive" => to_value(&self.archive_thread.run(ArchiveThread(ArchiveParams::parse(params)?)).await?),
            "thread.delete" => to_value(&self.delete_thread.run(DeleteThread(DeleteParams::parse(params)?)).await?),
            "thread.fork" => to_value(&self.fork_thread.run(ForkThread(ForkParams::parse(params)?)).await?),
            "thread.settle" => to_value(&self.settle_thread.run(SettleThread(SettleParams::parse(params)?)).await?),
            "thread.search" => to_value(&self.search_threads.run(SearchThreads(SearchParams::parse(params)?)).await?),
            "thread.family" => to_value(&self.read_family.run(ReadFamily { thread: FamilyParams::parse(params)?.thread }).await?),
            "thread.forceStop" => to_value(&self.force_stop_turn.run(ForceStopTurn(ForceStopParams::parse(params)?)).await?),
            "item.get" => to_value(&self.read_item.run(ReadItem(ItemGetParams::parse(params)?)).await?),
            "workflow.stop" => to_value(&self.stop_workflow.run(StopWorkflow(WorkflowStopParams::parse(params)?)).await?),
            "thread.mergeBack" => to_value(&self.merge_back.run(MergeBack(MergeBackParams::parse(params)?)).await?),
            "thread.rollback" => to_value(&self.roll_back_thread.run(RollBackThread(RollbackParams::parse(params)?)).await?),
            "thread.detach" => to_value(&self.detach_session.run(DetachSession(DetachParams::parse(params)?)).await?),
            "turn.retry" => to_value(&self.retry_turn.run(RetryTurn(RetryParams::parse(params)?)).await?),
            "thread.shelf" => to_value(&self.read_shelf.run(ReadShelf(ShelfParams::parse(params)?)).await?),
            other => unreachable!("{other} is no method of agent.lifecycle (SERVED)"),
        }
    }
}

#[async_trait]
impl Group for AgentLifecycleGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}
