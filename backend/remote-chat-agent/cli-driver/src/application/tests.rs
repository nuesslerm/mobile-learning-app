//! Which CLI a use case reaches, over doubles that note what they were asked.
use super::answer_approval::{AnswerApproval, AnswerApprovalHandler};
use super::forget_thread::{ForgetThread, ForgetThreadHandler};
use super::interrupt_turn::{InterruptTurn, InterruptTurnHandler};
use super::live::LiveSessions;
use super::ports::{Linker, SessionDriver};
use super::steer_turn::{SteerTurn, SteerTurnHandler};
use crate::domain::{ExecEvent, TurnRequest, Verdict};
use async_trait::async_trait;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use use_case::{blocking, UseCase};

/// The sessions of one CLI: whether they have the thread, and what every CLI was asked, in one list.
struct Cli {
    name: &'static str,
    has_thread: bool,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Cli {
    fn note(&self, what: &str) -> bool {
        self.asked.lock().unwrap().push(format!("{} {what}", self.name));
        self.has_thread
    }
}

#[async_trait]
impl SessionDriver for Cli {
    async fn start(&self, _: &str, _: &dyn Linker, _: &Path) -> Result<(), String> {
        Ok(())
    }

    async fn turn(&self, _: &str, _: &dyn Linker, _: &TurnRequest) -> Result<mpsc::Receiver<ExecEvent>, String> {
        Err("no turn runs here".into())
    }

    async fn steer(&self, _: &str, prompt: &str) -> Result<(), String> {
        if self.note(&format!("steer {prompt}")) { Ok(()) } else { Err("no turn is running".into()) }
    }

    fn interrupt(&self, _: &str) -> bool {
        self.note("interrupt")
    }

    fn answer(&self, _: &str, _: &str, _: Verdict) -> bool {
        self.note("answer")
    }

    fn answer_input(&self, _: &str, _: &str, _: Option<String>) -> bool {
        self.note("answer_input")
    }

    fn alive(&self, _: &str) -> bool {
        self.has_thread
    }

    fn forget(&self, _: &str) {
        self.note("forget");
    }

    fn close(&self, _: &str) -> bool {
        false
    }
}

/// The three CLIs, of which `owner` has the thread.
fn clis(owner: &str) -> (LiveSessions, Arc<Mutex<Vec<String>>>) {
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let cli = |name| Arc::new(Cli { name, has_thread: name == owner, asked: asked.clone() });
    (LiveSessions { claude: cli("claude"), codex: cli("codex"), opencode: cli("opencode") }, asked)
}

#[tokio::test]
async fn given_a_thread_of_one_cli_when_its_turn_is_steered_then_only_that_cli_is_asked_and_one_nobody_has_is_refused_by_codex() {
    // Given a thread of each CLI in turn, and one that none has
    for (owner, asked_of, taken) in [("claude", "claude", true), ("opencode", "opencode", true), ("codex", "codex", true), ("nobody", "codex", false)] {
        let (live, asked) = clis(owner);
        // When its turn is steered
        let steered = UseCase::bind(SteerTurnHandler::new(live)).run(SteerTurn { thread: "t".into(), prompt: "go".into() }).await;
        // Then only the CLI that has it is asked, and the refusal of Codex is the answer for a thread nobody has
        assert_eq!((steered.is_ok(), asked.lock().unwrap().clone()), (taken, vec![format!("{asked_of} steer go")]));
    }
}

#[test]
fn given_a_thread_of_one_cli_when_it_is_stopped_answered_and_forgotten_then_a_stop_and_a_forget_reach_every_cli_and_an_answer_ends_at_the_one_that_waited() {
    // Given a thread of Codex, the second CLI asked
    let (live, asked) = clis("codex");
    // When its turn is interrupted, an approval is answered and the conversation is let go
    let stopped = blocking::UseCase::bind(InterruptTurnHandler::new(live.clone())).run(InterruptTurn { thread: "t".into() });
    let answered = blocking::UseCase::bind(AnswerApprovalHandler::new(live.clone())).run(AnswerApproval { thread: "t".into(), approval: "a".into(), verdict: Verdict::Decline });
    let forgotten = blocking::UseCase::bind(ForgetThreadHandler::new(live)).run(ForgetThread { thread: "t".into() });
    // Then each says it reached the turn, and opencode is not asked for an answer Codex waited for
    assert_eq!((stopped, answered, forgotten), (Ok(true), Ok(true), Ok(())));
    let expected = ["claude interrupt", "codex interrupt", "opencode interrupt", "claude answer", "codex answer", "claude forget", "codex forget", "opencode forget"];
    assert_eq!(*asked.lock().unwrap(), expected);
}
