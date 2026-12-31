//! The `agent.queue` group: prompts that wait for a turn to end, and `turn.steer`. The engine decides every change of the queue; this group asks and starts what is due.
//! A queued prompt starts by itself when a turn ends, a steer ends the CLI and runs another in the same turn, and a forced stop holds the queue until `queue.resume`.
use agent_api_agent::queue::{self as api, AddParams, DeleteParams, EditHoldParams, EditParams, ListParams, MoveParams, ResumeParams, SteerParams};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use crate::application::queue::add_prompt::{AddPrompt, AddPromptHandler};
use crate::application::queue::delete_prompt::{DeletePrompt, DeletePromptHandler};
use crate::application::queue::edit_prompt::{EditPrompt, EditPromptHandler};
use crate::application::queue::hold_prompt::{HoldPrompt, HoldPromptHandler};
use crate::application::queue::list_queue::{ListQueue, ListQueueHandler};
use crate::application::queue::move_prompt::{MovePrompt, MovePromptHandler};
use crate::application::queue::resume_queue::{ResumeQueue, ResumeQueueHandler};
use crate::application::queue::steer_turn::{SteerTurn, SteerTurnHandler};
use rca_agent_core::{Call, Group, Served};
use std::sync::Arc;
use super::answers::{respond, to_value, Answer};
use super::runner::Runner;
use use_case::UseCase;

pub const SERVED: [Served; 8] = [
    Served::service(api::QUEUE_LIST, &[]),
    Served::service(api::QUEUE_ADD, &[]),
    Served::service(api::QUEUE_EDIT, &[]),
    Served::service(api::QUEUE_EDIT_HOLD, &[]),
    Served::service(api::QUEUE_MOVE, &[]),
    Served::service(api::QUEUE_DELETE, &[]),
    Served::cli(api::QUEUE_RESUME, &[]),
    Served::cli(api::TURN_STEER, &[]),
];

pub struct AgentQueueGroup {
    add_prompt: UseCase<AddPrompt>,
    delete_prompt: UseCase<DeletePrompt>,
    edit_prompt: UseCase<EditPrompt>,
    hold_prompt: UseCase<HoldPrompt>,
    list_queue: UseCase<ListQueue>,
    move_prompt: UseCase<MovePrompt>,
    resume_queue: UseCase<ResumeQueue>,
    steer_turn: UseCase<SteerTurn>,
}

impl AgentQueueGroup {
    pub fn new(runner: Arc<Runner>) -> AgentQueueGroup {
        let runner = runner.turns();
        AgentQueueGroup {
            add_prompt: UseCase::bind(AddPromptHandler::new(runner.clone())),
            delete_prompt: UseCase::bind(DeletePromptHandler::new(runner.clone())),
            edit_prompt: UseCase::bind(EditPromptHandler::new(runner.clone())),
            hold_prompt: UseCase::bind(HoldPromptHandler::new(runner.clone())),
            list_queue: UseCase::bind(ListQueueHandler::new(runner.clone())),
            move_prompt: UseCase::bind(MovePromptHandler::new(runner.clone())),
            resume_queue: UseCase::bind(ResumeQueueHandler::new(runner.clone())),
            steer_turn: UseCase::bind(SteerTurnHandler::new(runner.clone())),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Answer {
        let params = call.params;
        match call.method.name() {
            "queue.list" => to_value(&self.list_queue.run(ListQueue { thread: ListParams::parse(params)?.thread }).await?),
            "queue.add" => to_value(&self.add_prompt.run(AddPrompt(AddParams::parse(params)?)).await?),
            "queue.edit" => to_value(&self.edit_prompt.run(EditPrompt(EditParams::parse(params)?)).await?),
            "queue.editHold" => to_value(&self.hold_prompt.run(HoldPrompt(EditHoldParams::parse(params)?)).await?),
            "queue.move" => to_value(&self.move_prompt.run(MovePrompt(MoveParams::parse(params)?)).await?),
            "queue.delete" => to_value(&self.delete_prompt.run(DeletePrompt(DeleteParams::parse(params)?)).await?),
            "queue.resume" => to_value(&self.resume_queue.run(ResumeQueue(ResumeParams::parse(params)?)).await?),
            "turn.steer" => to_value(&self.steer_turn.run(SteerTurn(SteerParams::parse(params)?)).await?),
            other => unreachable!("{other} is no method of agent.queue (SERVED)"),
        }
    }
}

#[async_trait]
impl Group for AgentQueueGroup {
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
