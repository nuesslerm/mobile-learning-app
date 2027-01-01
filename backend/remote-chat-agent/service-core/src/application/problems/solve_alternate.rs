use crate::application::ports::generation::measurement::Attempt;
use crate::application::ports::generation::Task;
use crate::domain::problem::{examples, heading, instructions, parts, Answer, Source, Trial};
use serde_json::json;
use std::sync::Arc;
use super::schedule::Schedule;
use super::Problems;
use tokio::time::{Duration, Instant};
use use_case::{Handler, Message, UseCase};

/// Has a model solve the other reading of an ambiguous screenshot, and keeps it beside the main answer once that is complete.
pub struct SolveAlternate {
    defer: bool,
    parent: Answer,
    other: String,
    prompt: String,
    start: Instant,
}

impl Message for SolveAlternate {
    type Output = ();
    type Error = String;
}

pub struct SolveAlternateHandler {
    problems: Arc<Problems>,
}

impl SolveAlternateHandler {
    pub fn new(problems: Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<SolveAlternate> for SolveAlternateHandler {
    async fn handle(&self, SolveAlternate { defer, parent, other, prompt, start }: SolveAlternate) -> Result<(), String> {
        let owner = &self.problems;
        let mut events = owner.changes();
        let ready = async {
            loop {
                {
                    let library = owner.lock();
                    let Some(a) = library
                        .answers
                        .iter()
                        .find(|a| a.id == parent.id && a.generation == parent.generation)
                    else {
                        return false;
                    };
                    if a.status != "working" {
                        return a.status == "complete";
                    }
                }
                if let Err(tokio::sync::broadcast::error::RecvError::Closed) = events.recv().await {
                    return false;
                }
            }
        };
        let mut ready = Box::pin(ready);
        if defer && !ready.as_mut().await {
            return Ok(());
        }
        let id = owner.engine.new_id();
        let mut sources = parent.sources.clone();
        sources.push(Source {
            id: id.clone(),
            kind: "chat".into(),
            text: other.clone(),
            at: sources.last().map_or(0, |s| s.at),
            image: None,
            desktop: None,
        });
        let mut branch = Answer {
            problem: parent.problem.clone(),
            thread: owner.engine.new_id(),
            question: id.clone(),
            id,
            generation: 1,
            parent: Some(parent.id.clone()),
            sources,
            level: parent.level,
            read: true,
            status: "complete".into(),
            ..Default::default()
        };
        let task = Task {
            design: false,
            attempt: Attempt::new(&branch, false, start, owner.models.now).role("alternative"),
            question: Some(other),
            prompt,
            sources: Vec::new(),
            steering: None,
        };
        let result = owner
            .models
            .race_optional(task, start, |text| {
                branch.text = text.into();
                Ok(())
            })
            .await;
        result?;
        if !parts::problems(&branch.text, true).is_empty() {
            return Err("incomplete response".into());
        }
        if !defer && !ready.await {
            return Ok(());
        }
        let mut library = owner.lock();
        if !library.answers.iter().any(|a| {
            a.id == parent.id
                && a.generation == parent.generation
                && !a.archived
                && a.status == "complete"
        }) || library
            .answers
            .iter()
            .any(|a| a.previous.as_ref() == Some(&parent.id))
        {
            return Ok(());
        }
        branch.steps = parts::steps(&branch.text);
        branch.example_check = examples::check(&branch.text);
        if let Err(error) = owner.record_solution(&branch, &library, &branch.text) {
            tracing::warn!(event="reader.alternative_failed",%error);
            return Err(error);
        }
        library.answers.push(branch.clone());
        if let Err(error) = owner.save(&library) {
            library.answers.pop();
            tracing::error!(event="reader.persist_failed",%error);
            return Err(error);
        }
        owner.notify(&mut library, "problem.answer", json!({"answer":branch}));
        Ok(())
    }
}

const MARK: &str = "\nAlternative — ";

pub(super) fn primary(question: &str) -> &str {
    question
        .split_once(MARK)
        .map_or(question, |(main, _)| main.trim())
}

/// The other reading a first draft may name.
pub(super) struct Alternative {
    defer: bool,
    pseudo: bool,
}

impl Alternative {
    pub(super) fn new(schedule: &Schedule, entry: &Answer) -> Option<Self> {
        (entry.generation == 1 && entry.sources.last().is_some_and(|s| s.kind == "image"))
            .then_some(Self {
                defer: schedule.trial == Trial::Deferred,
                pseudo: schedule.pseudo,
            })
    }

    pub(super) fn start(self, owner: &Arc<Problems>, entry: &Answer, text: &str, start: Instant) {
        let Some(question) = heading(text, "Question") else {
            return;
        };
        let Some((main, alternate)) = question.split_once(MARK) else {
            return;
        };
        let other = alternate.lines().next().unwrap_or("").trim();
        if main.trim().is_empty()
            || other.is_empty()
            || other.len() > 1024
            || other.eq_ignore_ascii_case(main.trim())
        {
            return;
        }
        let parent = entry.clone();
        let remaining = Duration::from_secs(30)
            .saturating_sub((owner.models.now)().saturating_duration_since(start));
        let solve = UseCase::bind(SolveAlternateHandler::new(owner.clone()));
        let prompt = format!("{}\nThe screenshot is ambiguous. Use the same input but solve ONLY the alternate request. Do not generate any further alternatives.\nInput and first reading:\n{main}\nAlternate request:\n{other}", instructions(entry.level, self.pseudo, false, false));
        let other = other.to_owned();
        tokio::spawn(async move {
            let asked = SolveAlternate { defer: self.defer, parent, other, prompt, start };
            let _ = tokio::time::timeout(remaining, solve.run(asked)).await;
        });
    }
}
