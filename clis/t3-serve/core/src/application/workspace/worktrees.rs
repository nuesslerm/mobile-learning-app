//! The worktrees of a project with the setup each runs, and the diffs of a thread that works in one.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{Op, SetupBatch, SetupEvent};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;
use t3_contracts::wire;
use t3_contracts::time::iso;
use use_case::blocking::{Handler, Message};

/// The most lines of a stage's output a setup snapshot carries, and the most characters of one.
const TAIL_LINES: usize = 10;

const TAIL_WIDTH: usize = 400;

const DETAIL_WIDTH: usize = 200;

const ERROR_WIDTH: usize = 1000;

/// How long one look at a setup waits for it to finish before the snapshot so far is sent.
const SETUP_WAIT: Duration = Duration::from_secs(1);

/// A rest between two looks at a setup that said nothing new, for an agent API that does not wait itself.
const IDLE: Duration = Duration::from_millis(20);

fn clip(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

/// A directory name for a worktree: the branch as one plain segment, made unique to the project by a short hash of its directory.
pub(crate) fn worktree_name(branch: &str, project_dir: &str) -> String {
    let plain: String = branch.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' }).collect();
    let plain = plain.trim_start_matches(['-', '.']);
    let suffix = hex::encode(&Sha256::digest(project_dir.as_bytes())[..3]);
    format!("{}-{suffix}", clip(plain, 90))
}

/// A thread's worktree setup folded from the agent API's events into the snapshot T3 shows: the checkout (done: the worktree exists) and the
/// setup commands as one stage, whose detail is the command now running and whose tail is its latest output.
pub struct SetupFold {
    thread: String,
    worktree: String,
    branch: Option<String>,
    started: i64,
    ended: Option<i64>,
    steps: usize,
    finished_steps: usize,
    command: Option<String>,
    failed_step: Option<(usize, i32)>,
    tail: Vec<String>,
    outcome: Option<bool>,
    last_seq: u64,
}

impl SetupFold {
    pub fn new(thread: &str, worktree: &str, branch: Option<String>, now: i64) -> SetupFold {
        SetupFold { thread: thread.into(), worktree: worktree.into(), branch, started: now, ended: None, steps: 0, finished_steps: 0, command: None, failed_step: None, tail: vec![], outcome: None, last_seq: 0 }
    }

    pub(crate) fn last_seq(&self) -> u64 {
        self.last_seq
    }

    pub(crate) fn finished(&self) -> bool {
        self.outcome.is_some()
    }

    /// How the setup ended: none while it runs, else ok, or the words of what stopped it.
    pub(crate) fn result(&self) -> Option<Result<(), String>> {
        match (self.outcome?, self.phase(), self.failed_step) {
            (true, ..) => Some(Ok(())),
            (false, "cancelled", _) => Some(Err("Worktree setup cancelled.".into())),
            (false, _, Some((_, code))) => Some(Err(format!("Setup script exited with {code}."))),
            (false, ..) => Some(Err("Setup script failed.".into())),
        }
    }

    /// Takes the events of a batch; whether any was new.
    pub(crate) fn take(&mut self, batch: &SetupBatch, now: i64) -> bool {
        let mut changed = false;
        let seen = self.last_seq;
        for SetupEvent { seq, kind, data } in batch.events.iter().filter(|e| e.seq > seen) {
            changed = true;
            self.last_seq = *seq;
            match kind.as_str() {
                "setup.started" => self.steps = data["steps"].as_u64().unwrap_or(0) as usize,
                "step.started" => {
                    self.command = data["command"].as_str().map(str::to_string);
                    self.tail.clear();
                }
                "step.output" => {
                    let lines = data["data"].as_str().unwrap_or_default().lines().map(|l| clip(l, TAIL_WIDTH));
                    self.tail.extend(lines);
                    let cut = self.tail.len().saturating_sub(TAIL_LINES);
                    self.tail.drain(..cut);
                }
                "step.finished" => {
                    let code = data["exit_code"].as_i64().unwrap_or(0) as i32;
                    self.finished_steps += 1;
                    if code != 0 {
                        self.failed_step = Some((data["step"].as_u64().unwrap_or(0) as usize, code));
                    }
                    self.command = None;
                }
                "setup.finished" => {
                    self.outcome = Some(data["ok"].as_bool().unwrap_or(false));
                    self.ended = Some(now);
                }
                _ => {}
            }
        }
        changed
    }

    /// A setup that ended without every command finishing, and with none failing, was cut off: cancelled, or out of time.
    fn phase(&self) -> &'static str {
        match self.outcome {
            None => "running",
            Some(true) => "done",
            Some(false) if self.failed_step.is_none() && self.finished_steps < self.steps => "cancelled",
            Some(false) => "failed",
        }
    }

    pub(crate) fn snapshot(&self) -> Value {
        let phase = self.phase();
        let stage_status = match phase {
            "running" => "running",
            "done" if self.steps == 0 => "skipped",
            "done" => "done",
            "cancelled" => "skipped",
            _ => "failed",
        };
        let percent = (self.steps > 0).then(|| (self.finished_steps * 100 / self.steps) as u64);
        let error = match (phase, self.failed_step) {
            ("failed", Some((step, code))) => Some(clip(&format!("Setup command {} exited with code {code}.", step + 1), ERROR_WIDTH)),
            ("cancelled", _) => Some("The setup was cancelled.".to_string()),
            _ => None,
        };
        let mut script = Map::new();
        script.insert("id".into(), json!("setup-script"));
        script.insert("status".into(), json!(stage_status));
        script.insert("startedAt".into(), json!(iso(self.started)));
        script.insert("endedAt".into(), self.ended.map_or(Value::Null, |ms| json!(iso(ms))));
        script.insert("percent".into(), percent.map_or(Value::Null, |p| json!(p)));
        script.insert("detail".into(), self.command.as_deref().map_or(Value::Null, |c| json!(clip(c, DETAIL_WIDTH))));
        script.insert("tail".into(), json!(self.tail));
        let checkout = json!({"id": "checkout", "status": "done", "startedAt": iso(self.started), "endedAt": iso(self.started), "percent": 100, "detail": null, "tail": []});
        json!({
            "threadId": self.thread,
            "phase": phase,
            "startedAt": iso(self.started),
            "endedAt": self.ended.map_or(Value::Null, |ms| json!(iso(ms))),
            "branch": self.branch,
            "baseRef": null,
            "worktreePath": self.worktree,
            "setupScript": null,
            "stages": [checkout, Value::Object(script)],
            "error": error,
            "sequence": self.last_seq,
        })
    }
}

/// `orchestration.getTurnDiff` and `orchestration.getFullThreadDiff`: what changed in the thread's directory since the revision it is at.
/// The agent API keeps no base per turn, so only the diff from the thread's start to its last finished turn is one it can give.
pub struct ReadThreadDiff<'a> {
    pub payload: &'a Value,
    pub whole: bool,
}

impl Message for ReadThreadDiff<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadThreadDiff<'_>> for Core {
    fn handle(&mut self, ReadThreadDiff { payload, whole }: ReadThreadDiff<'_>) -> Result<Value, QueryFailure> {
        let tag = if whole { "OrchestrationGetFullThreadDiffError" } else { "OrchestrationGetTurnDiffError" };
        let refuse = |message: String| QueryFailure::Error(json!({"_tag": tag, "message": message}));
        let count = |key: &str| payload.get(key).and_then(Value::as_u64).ok_or_else(|| QueryFailure::Defect(format!("Expected a non-negative integer at [\"{key}\"]")));
        let thread = field(payload, "threadId")?;
        let to = count("toTurnCount")?;
        let from = if whole { 0 } else { count("fromTurnCount")? };
        if from > to {
            return Err(QueryFailure::Defect("fromTurnCount must be less than or equal to toTurnCount".into()));
        }
        if self.engine().read(|s| !s.threads.contains_key(thread)) {
            // The pin diffs the work of a thread it has none of as nothing; only a single turn's diff names the missing thread
            return if whole { Ok(json!({"threadId": thread, "fromTurnCount": 0, "toTurnCount": to, "diff": ""})) } else { Err(refuse(format!("Thread {thread} was not found."))) };
        }
        if payload.get("ignoreWhitespace").and_then(Value::as_bool) == Some(true) {
            return Err(refuse("The agent API cannot ignore whitespace in a diff.".into()));
        }
        let finished = self.finished_turns(thread);
        if from != 0 || to != finished {
            return Err(refuse(format!("Only the diff of turns 0 to {finished} (the thread's whole work) can be given: no revision is recorded for the start of each turn.")));
        }
        let root = self.thread_dir(thread);
        let op = if whole { Op::ThreadDiff { root } } else { Op::TurnDiff { root, base: "HEAD".into() } };
        let diff = self.agent().run(&op).map_err(|e| refuse(e.message()))?;
        Ok(json!({"threadId": thread, "fromTurnCount": from, "toTurnCount": to, "diff": diff["diff"].as_str().unwrap_or_default()}))
    }
}

/// `orchestration.getWorktreeThreadIds`: the live threads whose work is in the worktree at that path.
pub struct ListWorktreeThreads<'a>(pub &'a Value);

impl Message for ListWorktreeThreads<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListWorktreeThreads<'_>> for Core {
    fn handle(&mut self, ListWorktreeThreads(payload): ListWorktreeThreads<'_>) -> Result<Value, QueryFailure> {
        let path = field(payload, "worktreePath")?;
        let ids: Vec<String> = self.engine().read(|s| s.threads.iter().filter(|(_, row)| row["worktreePath"] == path && row["deletedAt"].is_null()).map(|(id, _)| id.clone()).collect());
        Ok(json!({"threadIds": ids}))
    }
}

/// `vcs.createWorktree`: the branch checked out in a worktree of its own (a new branch from `refName` when `newRefName` is given), which the
/// project's directory is the repository of. The worktree's path is the executor's.
pub struct CreateWorktree<'a>(pub &'a Value);

impl Message for CreateWorktree<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<CreateWorktree<'_>> for Core {
    fn handle(&mut self, CreateWorktree(payload): CreateWorktree<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        let ref_name = field(payload, "refName")?;
        let named = |key: &str| payload.get(key).and_then(Value::as_str).filter(|s| !s.is_empty());
        let (branch, base) = match named("newRefName") {
            Some(new) => (new, Some(named("baseRefName").unwrap_or(ref_name).to_string())),
            None => (ref_name, None),
        };
        let op = Op::WorktreeCreate { root: root.into(), worktree: worktree_name(branch, root), branch: branch.into(), base };
        let made = self.agent().run(&op).map_err(|e| QueryFailure::Error(json!({"_tag": "GitCommandError", "operation": "createWorktree", "command": "git worktree add", "cwd": root, "detail": e.message()})))?;
        Ok(json!({"worktree": {"path": made["path"], "refName": made["branch"]}}))
    }
}

/// `worktreeSetup.cancel`: whether a setup running in the thread's worktree was stopped.
pub struct CancelSetup<'a>(pub &'a Value);

impl Message for CancelSetup<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<CancelSetup<'_>> for Core {
    fn handle(&mut self, CancelSetup(payload): CancelSetup<'_>) -> Result<Value, QueryFailure> {
        let thread = field(payload, "threadId")?;
        let root = self.thread_dir(thread);
        let in_worktree = self.engine().read(|s| s.threads.get(thread).is_some_and(|r| r["worktreePath"].as_str().is_some_and(|p| !p.is_empty())));
        if !in_worktree {
            return Ok(json!({"cancelled": false}));
        }
        match self.agent().run(&Op::WorktreeSetupCancel { root }) {
            Ok(done) => Ok(json!({"cancelled": done["cancelled"].as_bool().unwrap_or(false)})),
            Err(e) => Err(QueryFailure::Error(wire::host_error(&e.message()))),
        }
    }
}

/// `subscribeWorktreeSetup`: the setup of the thread's worktree as the agent API has it so far, with its first snapshot; none (a null frame)
/// when the thread is in no worktree or no setup ran in it.
pub struct FollowSetup<'a>(pub &'a str);

impl Message for FollowSetup<'_> {
    type Output = Option<(SetupFold, Value)>;
    type Error = Infallible;
}

impl Handler<FollowSetup<'_>> for Core {
    fn handle(&mut self, FollowSetup(thread): FollowSetup<'_>) -> Result<Option<(SetupFold, Value)>, Infallible> {
        let Some(worktree) = self.setup_worktree(thread) else { return Ok(None) };
        let branch = self.engine().read(|s| s.threads.get(thread).and_then(|r| r["branch"].as_str().map(str::to_string)));
        let batch = match self.agent().setup_events(&worktree, 0, SETUP_WAIT) {
            Ok(batch) if batch.ran => batch,
            Ok(_) => return Ok(None),
            Err(e) => {
                self.log("worktree.setup.unreadable", &[("thread", thread.to_string()), ("message", e.message())]);
                return Ok(None);
            }
        };
        let mut fold = SetupFold::new(thread, &worktree, branch, self.now_ms());
        fold.take(&batch, self.now_ms());
        let first = fold.snapshot();
        Ok(Some((fold, first)))
    }
}

impl Core {
    /// The turns of a thread that are over: the count its diffs are taken at.
    fn finished_turns(&self, thread: &str) -> u64 {
        self.engine().read(|state| state.entities.get(thread).map_or(0, |e| e.runs.iter().filter(|r| r["status"] != "running").count() as u64))
    }

    /// The worktree a thread's setup runs in, none when the thread is not in one.
    fn setup_worktree(&self, thread: &str) -> Option<String> {
        self.engine().read(|s| s.threads.get(thread).and_then(|r| r["worktreePath"].as_str().filter(|p| !p.is_empty()).map(str::to_string)))
    }

    /// Follows the setup on a thread of its own, sending a snapshot to `to` (with the id of the stream) for each change, until it finishes, the
    /// agent API stops answering or `stop` is set.
    pub(crate) fn follow_setup(&self, thread: &str, mut fold: SetupFold, id: Value, to: Sender<(Value, Value)>, stop: Arc<AtomicBool>) {
        let (svc, thread) = (self.clone(), thread.to_string());
        let Some(worktree) = self.setup_worktree(&thread) else { return };
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) && !fold.finished() {
                match svc.agent().setup_events(&worktree, fold.last_seq(), SETUP_WAIT) {
                    Ok(batch) => {
                        if fold.take(&batch, svc.now_ms()) {
                            if to.send((id.clone(), fold.snapshot())).is_err() {
                                return;
                            }
                        } else if svc.waiter().wait("the setup stream ends", IDLE, &mut || stop.load(Ordering::SeqCst)) {
                            return;
                        }
                    }
                    Err(e) => {
                        svc.log("worktree.setup.follow.stopped", &[("thread", thread.clone()), ("message", e.message())]);
                        return;
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(seq: u64, kind: &str, data: Value) -> SetupEvent {
        SetupEvent { seq, kind: kind.into(), data }
    }

    #[test]
    fn given_the_setup_events_of_two_commands_when_folded_then_the_snapshot_follows_the_commands_and_ends_done() {
        // Given the events of a setup of two commands, the first still running
        let mut fold = SetupFold::new("t1", "/base/wt", Some("feature/x".into()), 1_000);
        let first = SetupBatch { ran: true, events: vec![event(1, "setup.started", json!({"steps": 2})), event(2, "step.started", json!({"step": 0, "command": "pnpm i"})), event(3, "step.output", json!({"step": 0, "stream": "stdout", "data": "a\nb\n"}))] };
        // When they are folded
        assert!(fold.take(&first, 2_000));
        // Then the snapshot is running at the command and shows its output
        let running = fold.snapshot();
        assert_eq!((running["phase"].clone(), running["sequence"].clone(), running["stages"][1]["detail"].clone(), running["stages"][1]["tail"].clone()), (json!("running"), json!(3), json!("pnpm i"), json!(["a", "b"])));
        // And when the rest arrives the setup is done with every command counted, and the events already folded change nothing
        let rest = SetupBatch { ran: true, events: first.events.iter().cloned().chain([event(4, "step.finished", json!({"step": 0, "exit_code": 0})), event(5, "step.started", json!({"step": 1, "command": "x"})), event(6, "step.finished", json!({"step": 1, "exit_code": 0})), event(7, "setup.finished", json!({"ok": true}))]).collect() };
        assert!(fold.take(&rest, 9_000));
        assert!(!fold.take(&rest, 10_000));
        let done = fold.snapshot();
        assert_eq!((done["phase"].clone(), done["stages"][1]["status"].clone(), done["stages"][1]["percent"].clone(), done["error"].clone(), done["endedAt"].clone()), (json!("done"), json!("done"), json!(100), Value::Null, json!(iso(9_000))));
    }

    #[test]
    fn given_a_setup_that_ended_by_a_failing_command_or_was_cut_off_when_folded_then_it_is_failed_or_cancelled() {
        // Given a command that exited 3, and a setup whose command never finished
        let mut failing = SetupFold::new("t1", "/w", None, 0);
        failing.take(&SetupBatch { ran: true, events: vec![event(1, "setup.started", json!({"steps": 2})), event(2, "step.started", json!({"step": 0, "command": "x"})), event(3, "step.finished", json!({"step": 0, "exit_code": 3})), event(4, "setup.finished", json!({"ok": false}))] }, 5);
        let mut cut = SetupFold::new("t1", "/w", None, 0);
        cut.take(&SetupBatch { ran: true, events: vec![event(1, "setup.started", json!({"steps": 1})), event(2, "step.started", json!({"step": 0, "command": "sleep 9"})), event(3, "setup.finished", json!({"ok": false}))] }, 5);
        // Then the first is failed saying which command and code, the second cancelled
        assert_eq!((failing.snapshot()["phase"].clone(), failing.snapshot()["error"].clone()), (json!("failed"), json!("Setup command 1 exited with code 3.")));
        assert_eq!(cut.snapshot()["phase"], "cancelled");
    }

    #[test]
    fn given_branches_and_project_directories_when_named_as_worktrees_then_the_name_is_one_plain_segment_unique_to_the_project() {
        // Given a branch with slashes and one that starts with a dot, in two projects
        let a = worktree_name("feature/login page", "/p/a");
        // Then the name is plain characters only, the two projects differ and one project always gets the same name
        assert!(a.starts_with("feature-login-page-") && a.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)), "{a}");
        assert_ne!(a, worktree_name("feature/login page", "/p/b"));
        assert_eq!(a, worktree_name("feature/login page", "/p/a"));
        assert!(!worktree_name(".hidden", "/p/a").starts_with('.'));
    }
}
