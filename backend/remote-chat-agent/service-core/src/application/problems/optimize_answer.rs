use crate::application::ports::generation::Task;
use crate::domain::library::Library;
use crate::domain::problem::{examples, heading, parts, Answer};
use agent_api_proto::Event;
use std::ops::ControlFlow::{self, Break, Continue};
use std::sync::Arc;
use super::schedule::Schedule;
use super::solve_alternate::primary;
use super::Problems;
use tokio::sync::broadcast::{error::RecvError, Receiver};
use tokio::time::{Duration, Instant};
use use_case::{Handler, Message};

/// Has a model write a faster approach to an answer, and keeps it when it is complete and unlike the approaches there are.
pub struct OptimizeAnswer {
    pub(super) entry: Answer,
    pub(super) task: Task,
    pub(super) schedule: Schedule,
    pub(super) start: Instant,
}

impl Message for OptimizeAnswer {
    type Output = ();
    type Error = String;
}

pub struct OptimizeAnswerHandler {
    problems: Arc<Problems>,
}

impl OptimizeAnswerHandler {
    pub fn new(problems: Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<OptimizeAnswer> for OptimizeAnswerHandler {
    async fn handle(&self, OptimizeAnswer { entry, mut task, schedule, start }: OptimizeAnswer) -> Result<(), String> {
        let owner = &self.problems;
        let Some(base) = entry.base.as_ref() else {
            return Ok(());
        };
        let mut events = owner.changes();
        if schedule.share_question {
            let remaining = Duration::from_secs(30)
                .saturating_sub((owner.models.now)().saturating_duration_since(start));
            let inferred = watch(owner, &mut events, |answers| {
                let Some(source) = answers.iter().find(|a| a.id == *base) else {
                    return Break(None);
                };
                shared_question(source)
            });
            let question = tokio::time::timeout(remaining, schedule.question(inferred))
                .await
                .ok()
                .flatten();
            let Some(question) = question else {
                let mut library = owner.lock();
                let design = library.answers.iter().any(|a| a.id == *base && parts::design(&a.text));
                if let Some(index) = library.position(&entry) {
                    library.answers[index].status = if design { "unavailable" } else { "failed" }.into();
                    owner.publish(&mut library, index);
                }
                if design {
                    return Ok(());
                }
                return Err("no question to improve on".into());
            };
            task.prompt.push_str(
                "\nTask inferred from this capture, including all visible constraints:\n",
            );
            task.prompt
                .push_str(primary(&question));
        }
        let follow_up = task.question.is_some();
        let mut draft = String::new();
        let result = owner
            .models
            .race_optional(task, start, |text| {
                draft = text.to_owned();
                Ok(())
            })
            .await;
        if result.is_ok() && !draft.contains("NO_DISTINCT_APPROACH") {
            let code = !follow_up || draft.contains("## Code");
            let invalid = parts::problems(&draft, code);
            if !invalid.is_empty() {
                if let Some((updated, _)) = owner
                    .repair_parts(&entry, &draft, &invalid, code, start)
                    .await
                {
                    draft = updated;
                }
            }
        }
        let remaining = Duration::from_secs(30)
            .saturating_sub((owner.models.now)().saturating_duration_since(start));
        let finished = watch(owner, &mut events, |answers| {
            match answers.iter().find(|a| a.id == *base) {
                Some(primary) if primary.base_complete || primary.status != "working" => {
                    Break(Some(primary.clone()))
                }
                Some(_) => Continue(()),
                None => Break(None),
            }
        });
        let ready = tokio::time::timeout(remaining, finished)
            .await
            .ok()
            .flatten();
        let mut library = owner.lock();
        let Some(index) = library.position(&entry) else {
            return Ok(());
        };
        let status = verdict(
            owner,
            &entry,
            &library,
            &draft,
            &result,
            follow_up,
            ready.as_ref(),
        );
        let answer = &mut library.answers[index];
        answer.status = status.into();
        if status == "complete" {
            answer.steps = parts::steps(&draft);
            answer.text = draft;
            answer.example_check = examples::check(&answer.text);
        }
        owner.publish(&mut library, index);
        if status == "failed" {
            return Err(result.err().unwrap_or_else(|| "no complete approach".into()));
        }
        Ok(())
    }
}

fn shared_question(source: &Answer) -> ControlFlow<Option<String>> {
    if parts::design(&source.text) {
        return Break(None);
    }
    let question = heading(&source.text, "Question");
    if source.status != "working" {
        return Break(question);
    }
    if !source.text.contains("\n## Answer") && !source.text.contains("\n## Code") {
        return Continue(());
    }
    // A two-line phone cue alone can precede a design proposal or a later Sources section.
    if question.as_ref().is_some_and(|q| q.lines().count() == 2 && q.lines().all(|l| l.starts_with("- ")))
        || source.text.contains("\n## Sources")
    {
        return Continue(());
    }
    Break(question)
}

/// What `look` finds in the answers, asked again after each event until it breaks.
async fn watch<T>(
    owner: &Problems,
    events: &mut Receiver<Arc<Event>>,
    look: impl Fn(&[Answer]) -> ControlFlow<Option<T>>,
) -> Option<T> {
    loop {
        let seen = look(&owner.lock().answers);
        if let Break(found) = seen {
            return found;
        }
        match events.recv().await {
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(_) => return None,
        }
    }
}

/// What became of an alternative, given its draft and the answer it is an alternative to.
fn verdict(
    owner: &Problems,
    entry: &Answer,
    library: &Library,
    draft: &str,
    result: &Result<(), String>,
    follow_up: bool,
    ready: Option<&Answer>,
) -> &'static str {
    if ready.is_some_and(|primary| parts::design(&primary.text)) || parts::design(draft) {
        return "unavailable";
    }
    let duplicate = result.is_ok()
        && parts::python(draft).is_some()
        && library.answers.iter().any(|a| {
            a.base == entry.base
                && a.status == "complete"
                && !parts::distinct(&a.text, draft)
        });
    let better = ready.is_some_and(|p| {
        (p.base_complete || p.status == "complete") && parts::distinct(&p.text, draft)
    });
    let newer = library
        .answers
        .iter()
        .skip_while(|a| a.id != entry.id || a.generation != entry.generation)
        .skip(1)
        .any(|a| a.thread == entry.thread && a.question == entry.question);
    let invalid = parts::problems(draft, true);
    let reused = follow_up
        && result.is_ok()
        && invalid == ["Code"]
        && !draft.contains("## Code")
        && ready.is_some_and(|a| {
            (a.base_complete || a.status == "complete") && !a.text.contains("## Code")
        });
    if newer || duplicate || reused || draft.contains("NO_DISTINCT_APPROACH") {
        "unavailable"
    } else if result.is_err()
        || !invalid.is_empty()
        || ready.is_none_or(|a| !a.base_complete && a.status != "complete")
    {
        "failed"
    } else if !better {
        "unavailable"
    } else {
        match owner.record_solution(entry, library, draft) {
            Ok(()) => "complete",
            Err(error) => {
                tracing::warn!(event="reader.approach_failed",%error);
                "failed"
            }
        }
    }
}
