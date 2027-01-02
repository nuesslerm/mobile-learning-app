use super::book::{webhook_view, ScheduleBook};
use super::failure::Failure;
use super::ports::Stored;
use crate::domain;
use agent_api_schedules::{watch, MutationResult, RunStatus, Schedule, TaskView, UpsertParams};
use rca_agent_core::token_digest;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Makes a schedule or changes the one of that id. A webhook gets its token with its first save, shown once and kept only as a digest.
pub struct SaveSchedule(pub UpsertParams);

impl Message for SaveSchedule {
    type Output = MutationResult;
    type Error = Failure;
}

pub struct SaveScheduleHandler {
    book: Arc<ScheduleBook>,
}

impl SaveScheduleHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<SaveSchedule> for SaveScheduleHandler {
    async fn handle(&self, SaveSchedule(p): SaveSchedule) -> Result<MutationResult, Failure> {
        let now = self.book.clock.now_ms();
        self.book.edit(|all, pending| {
            let at = p.id.as_deref().and_then(|id| all.iter().position(|s| s.task.id == id));
            if at.is_none() && p.require_existing == Some(true) {
                return Err(Failure::not_found(p.id.as_deref().unwrap_or_default()));
            }
            let mut stored = match at {
                Some(at) => all[at].clone(),
                None => {
                    let id = p.id.clone().unwrap_or_else(|| self.book.ids.id("sch"));
                    Stored { task: blank(&id, now, &p), token_digest: None, runs: Vec::new() }
                }
            };
            let task = &mut stored.task;
            (task.title, task.prompt, task.enabled, task.schedule) = (p.title.clone(), p.prompt.clone(), p.enabled, p.schedule.clone());
            (task.workspace, task.driver, task.model, task.thread) = (p.workspace.clone(), p.driver.clone(), p.model.clone(), p.thread.clone());
            (task.runtime_mode, task.interaction_mode, task.updated_at_ms) = (p.runtime_mode.clone(), p.interaction_mode.clone(), now);
            task.meta = p.meta.clone();
            task.next_run_ms = if task.enabled { domain::next_run(&task.schedule, now) } else { None };
            let mut minted = None;
            if !task.schedule.is_webhook() {
                stored.token_digest = None;
            } else if stored.token_digest.is_none() {
                let token = self.book.ids.token();
                stored.token_digest = Some(token_digest(&token));
                minted = Some(token);
            }
            stored.task.webhook = webhook_view(&stored);
            let view = stored.task.clone();
            match at {
                Some(at) => all[at] = stored,
                None => all.push(stored),
            }
            let (id, shown) = (view.id.clone(), view.clone());
            pending.push(Box::new(move |seq| watch::changed_event(seq, &id, watch::change::SAVED, Some(&shown))));
            Ok(MutationResult { task: view, webhook_token: minted })
        })
    }
}

fn blank(id: &str, now: u64, p: &UpsertParams) -> TaskView {
    TaskView {
        id: id.to_string(),
        title: String::new(),
        prompt: String::new(),
        enabled: p.enabled,
        schedule: Schedule::Webhook {},
        workspace: String::new(),
        driver: String::new(),
        model: None,
        thread: None,
        runtime_mode: None,
        interaction_mode: None,
        created_at_ms: now,
        updated_at_ms: now,
        next_run_ms: None,
        last_run_ms: None,
        last_run_status: RunStatus::Never,
        last_run_error: None,
        run_count: 0,
        webhook: None,
        meta: None,
    }
}
