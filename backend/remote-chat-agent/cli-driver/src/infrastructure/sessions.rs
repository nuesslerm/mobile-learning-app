//! The live sessions of every CLI that lives, as the service holds them: each action on a turn is a use case, and what only reads is asked here.
use super::claude_sessions::ClaudeSessions;
use super::codex_sessions::CodexSessions;
use super::opencode_sessions::OpencodeSessions;
use crate::application::answer_approval::{AnswerApproval, AnswerApprovalHandler};
use crate::application::answer_form::{AnswerForm, AnswerFormHandler};
use crate::application::answer_question::{AnswerQuestion, AnswerQuestionHandler};
use crate::application::forget_thread::{ForgetThread, ForgetThreadHandler};
use crate::application::interrupt_turn::{InterruptTurn, InterruptTurnHandler};
use crate::application::live::LiveSessions;
use crate::application::ports::{Linker, SessionDriver};
use crate::application::roll_back_turns::{RollBackTurns, RollBackTurnsHandler};
use crate::application::run_turn::{RunTurn, RunTurnHandler};
use crate::application::steer_turn::{SteerTurn, SteerTurnHandler};
use crate::domain::{ExecEvent, TurnRequest, Verdict};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use use_case::{blocking, UseCase};

pub struct Sessions {
    pub claude: Arc<ClaudeSessions>,
    pub codex: Arc<CodexSessions>,
    pub opencode: Arc<OpencodeSessions>,
    live: LiveSessions,
    roll_back: UseCase<RollBackTurns>,
    run: UseCase<RunTurn>,
    steer: UseCase<SteerTurn>,
}

impl Default for Sessions {
    fn default() -> Self {
        Sessions::new(ClaudeSessions::default())
    }
}

impl Sessions {
    pub fn new(claude: ClaudeSessions) -> Sessions {
        let (claude, codex, opencode) = (Arc::new(claude), Arc::<CodexSessions>::default(), Arc::<OpencodeSessions>::default());
        let live = LiveSessions { claude: claude.clone(), codex: codex.clone(), opencode: opencode.clone() };
        Sessions {
            roll_back: UseCase::bind(RollBackTurnsHandler::new(live.clone())),
            run: UseCase::bind(RunTurnHandler::new(live.clone())),
            steer: UseCase::bind(SteerTurnHandler::new(live.clone())),
            claude,
            codex,
            opencode,
            live,
        }
    }

    /// How long a live process may stay without a turn before it is closed, for each CLI; zero keeps it for ever.
    pub fn set_idle(&self, claude: Duration, codex: Duration, opencode: Duration) {
        self.claude.set_idle(claude);
        self.codex.set_idle(codex);
        self.opencode.set_idle(opencode);
    }

    pub async fn turn(&self, workspace: &str, linker: Arc<dyn Linker>, request: TurnRequest) -> Result<mpsc::Receiver<ExecEvent>, String> {
        self.run.run(RunTurn { workspace: workspace.into(), linker, request }).await
    }

    pub async fn steer(&self, thread: &str, prompt: &str) -> Result<(), String> {
        self.steer.run(SteerTurn { thread: thread.into(), prompt: prompt.into() }).await
    }

    pub async fn roll_back(&self, turns: RollBackTurns) -> Result<(), String> {
        self.roll_back.run(turns).await
    }

    pub fn interrupt(&self, thread: &str) -> bool {
        let Ok(asked) = blocking::UseCase::bind(InterruptTurnHandler::new(self.live.clone())).run(InterruptTurn { thread: thread.into() });
        asked
    }

    pub fn answer(&self, thread: &str, approval: &str, verdict: Verdict) -> bool {
        let Ok(waited) = blocking::UseCase::bind(AnswerApprovalHandler::new(self.live.clone())).run(AnswerApproval { thread: thread.into(), approval: approval.into(), verdict });
        waited
    }

    pub fn answer_input(&self, thread: &str, request: &str, answer: Option<String>) -> bool {
        let Ok(waited) = blocking::UseCase::bind(AnswerQuestionHandler::new(self.live.clone())).run(AnswerQuestion { thread: thread.into(), request: request.into(), answer });
        waited
    }

    pub fn answer_form(&self, thread: &str, request: &str, answers: Vec<String>) -> bool {
        let Ok(waited) = blocking::UseCase::bind(AnswerFormHandler::new(self.live.clone())).run(AnswerForm { thread: thread.into(), request: request.into(), answers });
        waited
    }

    pub fn forget(&self, thread: &str) {
        let Ok(()) = blocking::UseCase::bind(ForgetThreadHandler::new(self.live.clone())).run(ForgetThread { thread: thread.into() });
    }

    pub fn alive(&self, thread: &str) -> bool {
        self.live.all().into_iter().any(|d| d.alive(thread))
    }

    pub fn can_allow_edits(&self, thread: &str, approval: &str) -> bool {
        self.claude.can_allow_edits(thread, approval)
    }

    pub fn form_len(&self, thread: &str, request: &str) -> Option<usize> {
        self.codex.form_len(thread, request)
    }
}
