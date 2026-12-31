//! Commands and the runs they start, stop or resume.
use crate::application::core::Core;
use crate::application::engine::{Dispatched, Failure};
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::Op;
use crate::application::threads::forward::{Forwarded, is_forwarded};
use crate::application::threads::reads::failed;
use crate::application::workspace::projects::FORWARDED as FORWARDED_PROJECTS;
use crate::domain::command::{Command, Family};
use crate::domain::decider::{Effect, may_steer};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use t3_contracts::wire;
use use_case::blocking::{Handler, Message};

/// `orchestration.forceStopThread`: the agent API ends the CLI process now and holds the thread's queue.
pub struct ForceStopRun<'a>(pub &'a Value);

impl Message for ForceStopRun<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ForceStopRun<'_>> for Core {
    fn handle(&mut self, ForceStopRun(payload): ForceStopRun<'_>) -> Result<Value, QueryFailure> {
        let thread = self.thread_or_missing(payload, "OrchestrationV2ForceStopThreadError", json!({"threadId": field(payload, "threadId")?}))?;
        let turn = payload.get("runId").and_then(Value::as_str).map(|run| self.turn_of_started_run(run).unwrap_or_else(|| run.to_string()));
        let stopped = self.1.force_stop(&thread, turn).map_err(failed)?;
        Ok(json!({"outcome": stopped["outcome"], "sharedWithThreadIds": stopped["shared_with"]}))
    }
}

/// `orchestration.stopWorkflow`: stops what the thread's running turn runs in the background.
pub struct StopWorkflow<'a>(pub &'a Value);

impl Message for StopWorkflow<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<StopWorkflow<'_>> for Core {
    fn handle(&mut self, StopWorkflow(payload): StopWorkflow<'_>) -> Result<(), QueryFailure> {
        let (asked, workflow) = (field(payload, "threadId")?, field(payload, "subagentId")?);
        let thread = self.thread_or_missing(payload, "OrchestrationV2StopWorkflowError", json!({"threadId": asked, "subagentId": workflow, "reason": "unavailable"}))?;
        let turn = self.engine().active_run(&thread).map(|run| self.turn_of_started_run(&run).unwrap_or(run));
        let Some(turn) = turn else { return Err(QueryFailure::Error(json!({"_tag": "OrchestrationV2StopWorkflowError", "threadId": thread, "subagentId": workflow, "reason": "not-running", "message": "This workflow is no longer running."}))) };
        self.agent().run(&Op::WorkflowStop { thread, turn, workflow: Some(workflow.to_string()) }).map(drop).map_err(failed)
    }
}

/// `secrets.answerRequest`: the agent API never asks for a secret, so no request exists to answer, and what was sent goes nowhere.
pub struct AnswerSecret<'a>(pub &'a Value);

impl Message for AnswerSecret<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<AnswerSecret<'_>> for Core {
    fn handle(&mut self, AnswerSecret(payload): AnswerSecret<'_>) -> Result<(), QueryFailure> {
        field(payload, "threadId")?;
        field(payload, "turnItemId")?;
        let answer = &payload["answer"];
        let valid = match answer["type"].as_str() {
            Some("save") => answer["secret"].as_str().is_some_and(|s| !s.trim().is_empty()),
            Some("decline") => true,
            _ => false,
        };
        if !valid {
            return Err(QueryFailure::Defect("Expected the answer to be save with a secret or decline at [\"answer\"]".into()));
        }
        let thread = field(payload, "threadId")?;
        self.log("secret.answer.unknown", &[("thread", thread.to_string())]);
        if self.row(thread).is_none() {
            return Err(QueryFailure::Error(wire::thread_missing_error("SecretRequestError", thread, json!({"reason": "load_failed"}))));
        }
        Err(QueryFailure::Error(json!({"_tag": "SecretRequestError", "reason": "not_found", "message": "This secret request no longer exists."})))
    }
}

/// Follows the runs a restart left running; called once, when the server starts.
pub struct ResumeRuns;

impl Message for ResumeRuns {
    type Output = ();
    type Error = Infallible;
}

impl Handler<ResumeRuns> for Core {
    fn handle(&mut self, ResumeRuns: ResumeRuns) -> Result<(), Infallible> {
        self.1.resume();
        // A worktree the server was making when it stopped is made again (or found, when it was recorded): the run still waits for it
        for (thread, run) in self.engine().read(|state| state.entities.iter().flat_map(|(t, e)| e.runs.iter().filter(|r| r["status"] == "preparing" && r["workspacePreparation"].is_object()).map(move |r| (t.clone(), r["id"].as_str().unwrap_or_default().to_string()))).collect::<Vec<_>>()) {
            self.prepare_run(&thread, &run);
        }
        Ok(())
    }
}

/// Decides and stores a command, then starts or stops the run it asked for.
pub struct DispatchCommand<'a> {
    pub family: Family,
    pub raw: &'a Value,
}

impl Message for DispatchCommand<'_> {
    type Output = Dispatched;
    type Error = Failure;
}

impl Handler<DispatchCommand<'_>> for Core {
    fn handle(&mut self, DispatchCommand { family, raw }: DispatchCommand<'_>) -> Result<Dispatched, Failure> {
        self.dispatch_as(family, raw, true)
    }
}

impl Core {
    pub(crate) fn start_thread_event_follow(&self, thread: &str, stop: Arc<AtomicBool>) {
        if self.agent().configured() && self.thread_for_agent(thread).is_some() {
            let runner = self.1.clone();
            let thread = thread.to_string();
            std::thread::spawn(move || runner.follow_thread_events(&thread, &stop));
        }
    }

    /// `dispatch`, where `announce` says whether a thread it makes is made in the agent API at once. A launch that starts a run as it makes the
    /// thread leaves that to the run.
    pub(crate) fn dispatch_as(&self, family: Family, raw: &Value, announce: bool) -> Result<Dispatched, Failure> {
        let parsed = Command::parse(raw, family).ok();
        let fresh = |cmd: &Command| !self.0.engine.accepted(&cmd.command_id).unwrap_or(false);
        let steering = parsed.as_ref().filter(|cmd| family == Family::Thread && may_steer(cmd));
        let _steer_guard = steering.map(|_| self.3.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        let steer = if let Some(cmd) = steering {
            let refused = |message| Failure::Refused { command_id: cmd.command_id.clone(), command_type: cmd.kind.clone(), message };
            if self.0.engine.accepted(&cmd.command_id).map_err(|error| refused(error.0))? {
                None
            } else {
                self.forward_steer(cmd).map_err(refused)?
            }
        } else {
            None
        };
        let forwarded = match &parsed {
            Some(cmd) if family == Family::Thread && is_forwarded(&cmd.kind) && fresh(cmd) && cmd.str("threadId").or(cmd.str("sourceThreadId")).is_none_or(|t| self.0.engine.thread_exists(t)) => {
                let outcome = self.forward(cmd).map_err(|message| Failure::Refused { command_id: cmd.command_id.clone(), command_type: cmd.kind.clone(), message })?;
                Some((cmd.clone(), outcome))
            }
            _ => None,
        };
        if let Some((cmd, Forwarded::Kept)) = &forwarded {
            let sequence = self.0.engine.read(|state| state.last_sequence);
            self.log("command.kept", &[("type", cmd.kind.clone())]);
            return Ok(Dispatched { sequence, row: None, effect: None, replayed: false });
        }
        let project = parsed.as_ref().filter(|cmd| family == Family::Project && FORWARDED_PROJECTS.contains(&cmd.kind.as_str()) && fresh(cmd));
        if let Some(cmd) = project {
            self.project_before(cmd).map_err(|message| Failure::Refused { command_id: cmd.command_id.clone(), command_type: cmd.kind.clone(), message })?;
        }
        let dispatched = self.0.engine.dispatch(family, steer.as_ref().unwrap_or(raw))?;
        if let Some((cmd, _)) = &forwarded {
            self.mirror(cmd);
        }
        if !dispatched.replayed {
            if let Some(cmd) = project {
                self.project_after(cmd);
            }
            if let Some(cmd) = parsed.as_ref().filter(|cmd| announce && family == Family::Thread && cmd.kind == "thread.create") {
                self.thread_created(cmd);
            }
        }
        match &dispatched.effect {
            Some(Effect::Launch(launch)) => self.1.launch(launch.clone()),
            Some(Effect::Queue(launch)) => self.1.queue(launch.clone()),
            Some(Effect::Interrupt { thread_id, hold }) => self.1.interrupt(thread_id, *hold),
            Some(Effect::Follow { thread_id, run_id }) => self.1.resume_queue(thread_id, run_id.clone()),
            Some(Effect::Prepare { thread_id, run_id }) => self.prepare_run(thread_id, run_id),
            None => {}
        }
        Ok(dispatched)
    }
}
