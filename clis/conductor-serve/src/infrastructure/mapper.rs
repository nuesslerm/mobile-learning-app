//! Hands an operation read from the desktop's wire to its use case.
use crate::application::chats::{CreateChat, CreateChatHandler, RenameChat, RenameChatHandler, RollBackChat, RollBackChatHandler, ShowContextUsage, ShowContextUsageHandler, ShowHistory, ShowHistoryHandler};
use crate::application::ports::{Agent, State};
use crate::application::turns::{AnswerApproval, AnswerApprovalHandler, AnswerQuestion, AnswerQuestionHandler, CancelTurn, CancelTurnHandler, StartTurn, StartTurnHandler, SteerTurn, SteerTurnHandler};
use crate::application::workspaces::{CreateWorkspace, CreateWorkspaceHandler};
use crate::domain::operation::{Mapped, Operation};
use use_case::blocking::UseCase;

pub struct Mapper<'a> {
    pub agent: &'a mut dyn Agent,
    pub state: &'a mut dyn State,
    pub project: &'a str,
    pub repository: &'a str,
}

impl Mapper<'_> {
    pub fn run(&mut self, operation: Operation<'_>) -> Result<Mapped, String> {
        let (agent, state) = (&mut *self.agent, &mut *self.state);
        match operation {
            Operation::Workspace { id, project, name, branch, base, path } => {
                UseCase::bind(CreateWorkspaceHandler::new(agent, state, self.project, self.repository)).run(CreateWorkspace { id, project, name, branch, base, path })
            }
            Operation::Chat { id, workspace, driver, model } => UseCase::bind(CreateChatHandler::new(agent, state)).run(CreateChat { id, workspace, driver, model }),
            Operation::RenameChat { chat, title } => UseCase::bind(RenameChatHandler::new(agent, state)).run(RenameChat { chat, title }),
            Operation::History { chat, limit, offset } => UseCase::bind(ShowHistoryHandler::new(agent, state)).run(ShowHistory { chat, limit, offset }),
            Operation::ContextUsage { chat, rpc_id } => UseCase::bind(ShowContextUsageHandler::new(agent, state)).run(ShowContextUsage { chat, rpc_id }),
            Operation::Rollback { chat, session, count, rpc_id, invoke_id } => UseCase::bind(RollBackChatHandler::new(agent, state)).run(RollBackChat { chat, session, count, rpc_id, invoke_id }),
            Operation::Turn { chat, workspace, turn, user_message, driver, prompt, attachment_paths, model, config } => {
                UseCase::bind(StartTurnHandler::new(agent, state)).run(StartTurn { chat, workspace, turn, user_message, driver, prompt, attachment_paths, model, config })
            }
            Operation::Steer { rpc_id, chat, user_message, prompt } => UseCase::bind(SteerTurnHandler::new(agent, state)).run(SteerTurn { rpc_id, chat, user_message, prompt }),
            Operation::Cancel { chat, turn } => UseCase::bind(CancelTurnHandler::new(agent, state)).run(CancelTurn { chat, turn }),
            Operation::QuestionReply { id, answers } => UseCase::bind(AnswerQuestionHandler::new(agent, state)).run(AnswerQuestion { id, answers }),
            Operation::ApprovalReply { id, decision, plan } => UseCase::bind(AnswerApprovalHandler::new(agent, state)).run(AnswerApproval { id, decision, plan }),
            Operation::Native => Ok(Mapped::Forward),
        }
    }
}
