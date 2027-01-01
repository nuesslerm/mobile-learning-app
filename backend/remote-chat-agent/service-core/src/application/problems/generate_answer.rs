use crate::application::ports::generation::Task;
use crate::domain::library::turn;
use crate::domain::problem::{examples, parts, useful, Answer};
use agent_api_agent::{Role, ThreadEvent};
use serde_json::json;
use std::sync::Arc;
use super::schedule::Schedule;
use super::solve_alternate::Alternative;
use super::Problems;
use tokio::time::Instant;
use use_case::{Handler, Message};

/// Has the models write an answer, streaming it to the library and its thread, and repairs the parts that came out incomplete.
pub struct GenerateAnswer {
    pub(super) entry: Answer,
    pub(super) task: Task,
    pub(super) schedule: Schedule,
    pub(super) draft: Option<super::schedule::RevisionDraft>,
    pub(super) start: Instant,
}

impl Message for GenerateAnswer {
    type Output = ();
    type Error = String;
}

pub struct GenerateAnswerHandler {
    problems: Arc<Problems>,
}

impl GenerateAnswerHandler {
    pub fn new(problems: Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<GenerateAnswer> for GenerateAnswerHandler {
    async fn handle(
        &self,
        GenerateAnswer {
            entry,
            task,
            schedule,
            draft,
            start,
        }: GenerateAnswer,
    ) -> Result<(), String> {
        let owner = &self.problems;
        let requires_code = entry.parent.is_none() || entry.previous.is_some();
        let repairing = needs_repair(&entry, requires_code);
        let mut published = if repairing {
            entry.text.clone()
        } else {
            String::new()
        };
        let mut started = false;
        let mut alternative = Alternative::new(&schedule, &entry);
        let (mut result, preserved) = if repairing {
            (Ok(()), false)
        } else {
            let mut emit = |text: &str, published: &mut String| {
                let mut library = owner.lock();
                let index = library.position(&entry).ok_or("expired answer")?;
                if !started && useful(text) {
                    owner.begin(&entry, &library)?;
                    started = true;
                    if let Some(alternate) = alternative.take() {
                        alternate.start(owner, &entry, text, start);
                    }
                }
                if started && useful(text) {
                    let delta = text.strip_prefix(published.as_str()).ok_or("conflicting answer")?;
                    owner
                        .engine
                        .record(
                            &entry.thread,
                            Some(&turn(&entry)),
                            ThreadEvent::message_delta(Role::Assistant, delta.into()),
                        )
                        .map_err(|e| e.0)?;
                    *published = text.into();
                }
                let a = &mut library.answers[index];
                let offset = a.text.len();
                let (offset, delta) = text
                    .strip_prefix(&a.text)
                    .map_or((0, text), |v| (offset, v));
                let edits = parts::edits(&a.text, text);
                let event = json!({"id":entry.id,"generation":entry.generation,"thread":entry.thread,"question":entry.question,"level":entry.level,"offset":offset,"text":delta,"edits":edits});
                a.text = text.into();
                owner.notify(&mut library, "problem.delta", event);
                Ok(())
            };
            let forward = |text: &str| emit(&parts::code_heading(text), &mut published);
            let result = match draft {
                Some(draft) => draft.publish(forward).await,
                None => owner.models.race(task, start, forward).await,
            };
            finish_design(result, &mut published, emit)
        };
        let mut fixed = None;
        let mut missing = parts::problems(&published, requires_code);
        if started && result.is_ok() && !missing.is_empty() && usable(&missing) {
            let mut library = owner.lock();
            let Some(index) = library.position(&entry) else {
                return Ok(());
            };
            let answer = &mut library.answers[index];
            answer.base_complete = true;
            answer.steps = parts::steps(&published);
            answer.missing = missing.iter().map(|s| s.to_string()).collect();
            answer.example_check = examples::check(&published);
            owner.publish(&mut library, index);
        }
        if !missing.is_empty()
            && !owner.models.experiment()
            && (started || repairing)
            && (owner.models.now)().saturating_duration_since(start)
                < tokio::time::Duration::from_secs(30)
        {
            fixed = owner
                .repair_parts(&entry, &published, &missing, requires_code, start)
                .await;
            if let Some((updated, _)) = &fixed {
                missing = parts::problems(updated, requires_code);
                if missing.is_empty() {
                    result = Ok(());
                }
            }
        }
        let mut library = owner.lock();
        let Some(index) = library.position(&entry) else {
            return Ok(());
        };
        if repairing && fixed.is_some() {
            match owner.begin(&entry, &library) {
                Ok(()) => started = true,
                Err(error) => {
                    result = Err(error);
                    fixed = None;
                    missing = parts::problems(&published, requires_code);
                }
            }
        }
        let a = &mut library.answers[index];
        if let Some((updated, patch)) = fixed {
            let correction = if repairing {
                updated.clone()
            } else {
                format!("\n\nCorrection\n\n{patch}")
            };
            match owner.engine.record(
                &entry.thread,
                Some(&turn(&entry)),
                ThreadEvent::message_delta(Role::Assistant, correction),
            ) {
                Ok(_) => a.text = updated,
                Err(error) => result = Err(error.0),
            }
        }
        a.steps = parts::steps(&a.text);
        a.example_check = examples::check(&a.text);
        a.missing = missing.iter().map(|s| s.to_string()).collect();
        if !usable(&missing) && result.is_ok() {
            result = Err("incomplete response".to_string());
        }
        a.base_complete = result.is_ok() || preserved;
        if let Err(ref error) = result {
            tracing::warn!(event="reader.generation_failed",%error);
        }
        a.status = if result.is_ok() { "complete" } else { "failed" }.into();
        if started {
            owner.finish_turn(&entry, a);
        }
        owner.publish(&mut library, index);
        result
    }
}

fn finish_design(
    result: Result<(), String>,
    published: &mut String,
    mut emit: impl FnMut(&str, &mut String) -> Result<(), String>,
) -> (Result<(), String>, bool) {
    let deadline = match result.as_ref().map_err(String::as_str) {
        Ok(()) => false,
        Err("reader deadline") => true,
        _ => return (result, false),
    };
    let Some(full) = parts::with_design_diagram(published, deadline) else {
        return (result, false);
    };
    match emit(&full, published) {
        Ok(()) => (result, deadline),
        Err(error) => (Err(error), false),
    }
}

fn usable(missing: &[&str]) -> bool {
    missing
        .iter()
        .all(|part| matches!(*part, "Example" | "Takeaway" | "Walkthrough"))
}

fn needs_repair(entry: &Answer, requires_code: bool) -> bool {
    entry.generation > 1
        && useful(&entry.text)
        && !parts::problems(&entry.text, requires_code).is_empty()
}
