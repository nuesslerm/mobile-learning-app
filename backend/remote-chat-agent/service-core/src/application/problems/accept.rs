use crate::domain::library::{presses, receipt};
use crate::domain::problem::{parts, Answer, Capture, Mode};
use serde_json::{json, Value};
use std::sync::Arc;
use super::schedule::Schedule;
use super::Problems;
use tokio::time::Instant;

impl Problems {
    /// Makes a capture the answers it asks for and starts writing them; one that was accepted before gets its receipt again.
    pub(crate) fn capture(self: &Arc<Self>, capture: Capture) -> Result<Value, String> {
        self.capture_at(capture, (self.models.now)())
    }

    pub(super) fn capture_at(self: &Arc<Self>, capture: Capture, start: Instant) -> Result<Value, String> {
        self.accept_capture(capture, start, None)
    }

    pub(super) fn accept_capture(
        self: &Arc<Self>,
        mut capture: Capture,
        start: Instant,
        mut draft: Option<super::schedule::RevisionDraft>,
    ) -> Result<Value, String> {
        capture.validate()?;
        let mut library = self.lock();
        if let Some(answer) = library.accepted(&capture.id) {
            return Ok(receipt(answer));
        }
        if library.deleted.contains(&capture.id) {
            return Err("deleted capture".into());
        }
        let mut parent = if capture.mode == Mode::New {
            None
        } else {
            capture
                .parent
                .as_ref()
                .or(library.selected.as_ref())
                .map(|id| {
                    library
                        .answers
                        .iter()
                        .find(|a| a.id == *id && !a.archived)
                        .cloned()
                        .ok_or("unavailable destination")
                })
                .transpose()?
        };
        let revise = capture.mode == Mode::Revise;
        if revise {
            if let Some(selected) = parent.as_ref() {
                parent = Some(library.latest_revision(selected).clone());
            }
        }
        if parent.is_none() && (revise || capture.mode == Mode::Fork) {
            return Err("missing parent".into());
        }
        let problem = parent
            .as_ref()
            .map_or_else(|| capture.id.clone(), |a| a.problem.clone());
        let mut sources = parent
            .as_ref()
            .map(|a| a.sources.clone())
            .unwrap_or_default();
        let initial = sources.len();
        for mut source in capture.sources.drain(..) {
            if sources.iter().any(|s| s.id == source.id) {
                continue;
            }
            if let Some(image) = source.image.take() {
                if source.desktop.is_none()
                    && sources.iter().filter(|s| s.kind == "image").any(|s| {
                        if s.ax() != source.ax() {
                            return false;
                        }
                        self.store
                            .get(&problem, &s.id)
                            .as_ref()
                            .and_then(Value::as_str)
                            == Some(image.as_str())
                    })
                {
                    continue;
                }
                self.save_image(&problem, &source.id, &image)?;
            }
            if source.kind == "image"
                && !self
                    .store
                    .get(&problem, &source.id)
                    .is_some_and(|v| v.is_string())
            {
                return Err("missing screenshot".into());
            }
            presses::insert(&mut sources, source);
        }
        if sources.len() == initial {
            return parent
                .as_ref()
                .map(receipt)
                .ok_or_else(|| "empty capture".into());
        }
        let fork = capture.mode == Mode::Fork
            || !revise
                && parent.as_ref().is_some_and(|p| {
                    library.answers.iter().any(|a| {
                        a.thread == p.thread
                            && a.parent.as_ref().is_some_and(|id| {
                                library.answers.iter().any(|ancestor| {
                                    ancestor.id == *id && ancestor.question == p.question
                                })
                            })
                            && a.question != p.question
                    })
                });
        let thread = parent
            .as_ref()
            .filter(|_| !fork)
            .map_or_else(|| self.engine.new_id(), |p| p.thread.clone());
        let id = capture.id;
        let entry = Answer {
            problem,
            thread,
            question: parent
                .as_ref()
                .filter(|_| revise)
                .map_or_else(|| id.clone(), |p| p.question.clone()),
            previous: parent.as_ref().filter(|_| revise).map(|p| p.id.clone()),
            parent: parent.as_ref().map(|p| p.id.clone()),
            read: parent.as_ref().is_none_or(|p| revise && p.read),
            level: parent.as_ref().map_or(0, |p| p.level),
            id,
            sources,
            status: "working".into(),
            generation: 1,
            ..Default::default()
        };
        if entry.parent.is_none() {
            self.ensure_thread(&entry, &library)?;
        }
        let old_selection = library.selected.clone();
        if parent.is_none() || (revise && library.selected == entry.parent) {
            library.selected = Some(entry.id.clone());
        }
        let mut work = vec![entry.clone()];
        if !self.models.experiment() && needs_alternatives(&entry, parent.as_ref()) {
            for level in entry.level + 1..=2 {
                let prior = library.answers.iter().rev().find(|a| {
                    a.question == entry.question && a.level == level && a.status != "unavailable"
                });
                let variant = Answer {
                    id: self.engine.new_id(),
                    thread: prior.map_or_else(|| self.engine.new_id(), |a| a.thread.clone()),
                    level,
                    base: Some(entry.id.clone()),
                    previous: prior.map(|a| a.id.clone()),
                    parent: prior.map(|a| a.id.clone()).or_else(|| entry.parent.clone()),
                    ..entry.clone()
                };
                work.push(variant);
            }
        }
        if let (Some(pending), Some(previous)) = (&mut draft, &entry.previous) {
            pending.confirm_parent(previous);
        }
        let original_len = library.answers.len();
        library.answers.extend(work.iter().cloned());
        if let Err(e) = self.save(&library) {
            library.answers.truncate(original_len);
            library.selected = old_selection;
            return Err(e);
        }
        let schedule = Schedule::new(capture.pseudo, capture.steer, capture.trial);
        for item in work {
            self.notify(&mut library, "problem.answer", json!({"answer":item}));
            self.schedule(&library, item, schedule.clone(), start, draft.take());
        }
        Ok(receipt(&entry))
    }
}

fn needs_alternatives(entry: &Answer, parent: Option<&Answer>) -> bool {
    if parent.is_none() || entry.previous.is_some() {
        let proposal = entry.sources.iter().any(|s| s.ax().is_some_and(|doc| doc.design_title()));
        if proposal || parent.is_some_and(|p| parts::design(&p.text)) {
            return false;
        }
    }
    entry.sources.iter().any(|s| s.kind == "image")
        || entry.sources.last().is_some_and(|s| s.text.to_lowercase().contains("optimiz"))
}
