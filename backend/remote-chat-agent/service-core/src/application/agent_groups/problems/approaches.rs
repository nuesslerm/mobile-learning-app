use super::{generation::Task, Problems};
use crate::domain::problem::{parts, Answer};
use agent_api_agent::{FinishReason, Role, ThreadEvent};
use agent_api_proto::Event;
use std::ops::ControlFlow::{self, Break, Continue};
use std::sync::Arc;
use tokio::sync::broadcast::{error::RecvError, Receiver};
use tokio::time::{Duration, Instant};

impl Problems {
    pub(super) fn record_solution(
        &self,
        entry: &Answer,
        library: &super::Library,
        draft: &str,
    ) -> Result<(), String> {
        self.begin(entry, library)?;
        let record = |event| {
            self.engine
                .record(&entry.thread, Some(&super::turns::turn(entry)), event)
                .map_err(|e| e.0)
        };
        record(ThreadEvent::message_delta(
            Role::Assistant,
            draft.to_owned(),
        ))?;
        record(ThreadEvent::TurnFinished {
            reason: FinishReason::Completed,
            cause: None,
            provider_completion: None,
        })?;
        Ok(())
    }

    /// What `look` finds in the answers, asked again after each event until it breaks.
    async fn watch<T>(
        &self,
        events: &mut Receiver<Arc<Event>>,
        look: impl Fn(&[Answer]) -> ControlFlow<Option<T>>,
    ) -> Option<T> {
        loop {
            let seen = look(&self.lock().answers);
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
        &self,
        entry: &Answer,
        library: &super::Library,
        draft: &str,
        result: &Result<(), String>,
        follow_up: bool,
        ready: Option<&Answer>,
    ) -> &'static str {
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
            match self.record_solution(entry, library, draft) {
                Ok(()) => "complete",
                Err(error) => {
                    tracing::warn!(event="reader.approach_failed",%error);
                    "failed"
                }
            }
        }
    }

    pub(super) async fn optimize(
        self: Arc<Self>,
        entry: Answer,
        mut task: Task,
        schedule: super::scheduling::Schedule,
        start: Instant,
    ) {
        let Some(base) = entry.base.as_ref() else {
            return;
        };
        let mut events = self.events.subscribe();
        if self.models.share_task && entry.previous.is_none() && entry.parent.is_none() {
            let remaining = Duration::from_secs(30)
                .saturating_sub((self.models.now)().saturating_duration_since(start));
            let inferred = self.watch(&mut events, |answers| {
                let Some(source) = answers.iter().find(|a| a.id == *base) else {
                    return Break(None);
                };
                if source.text.contains("\n## Answer")
                    || source.text.contains("\n## Code")
                    || source.status != "working"
                {
                    return Break(crate::domain::problem::heading(&source.text, "Question"));
                }
                Continue(())
            });
            let question = tokio::time::timeout(remaining, schedule.question(inferred))
                .await
                .ok()
                .flatten();
            let Some(question) = question else {
                let mut library = self.lock();
                if let Some(index) = Self::position(&library, &entry) {
                    library.answers[index].status = "failed".into();
                    self.publish(&mut library, index);
                }
                return;
            };
            task.prompt.push_str(
                "\nTask inferred from this capture, including all visible constraints:\n",
            );
            task.prompt
                .push_str(super::alternatives::primary(&question));
        }
        let follow_up = task.question.is_some();
        let mut draft = String::new();
        let result = self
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
                if let Some((updated, _)) = self
                    .repair_parts(&entry, &draft, &invalid, code, start)
                    .await
                {
                    draft = updated;
                }
            }
        }
        let remaining = Duration::from_secs(30)
            .saturating_sub((self.models.now)().saturating_duration_since(start));
        let finished = self.watch(&mut events, |answers| {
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
        let mut library = self.lock();
        let Some(index) = Self::position(&library, &entry) else {
            return;
        };
        let status = self.verdict(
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
            answer.example_check = crate::domain::problem::examples::check(&answer.text);
        }
        self.publish(&mut library, index);
    }
}
