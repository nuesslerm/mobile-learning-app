use super::{Library, Problems};
use crate::domain::problem::{Answer, Source};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Serialize, Deserialize)]
pub(super) struct Repeat {
    pub answer: String,
    pub source: Source,
}

impl Library {
    pub(super) fn accepted(&self, id: &str) -> Option<&Answer> {
        let id = self
            .repeats
            .iter()
            .find(|r| r.source.id == id)
            .map_or(id, |r| r.answer.as_str());
        self.answers.iter().find(|a| a.id == id)
    }

    pub(super) fn latest_revision<'a>(&'a self, selected: &'a Answer) -> &'a Answer {
        self.answers
            .iter()
            .rev()
            .find(|a| {
                a.thread == selected.thread
                    && a.question == selected.question
                    && a.status != "unavailable"
            })
            .unwrap_or(selected)
    }
}

impl Problems {
    pub(super) fn save_image(&self, problem: &str, id: &str, image: &str) -> Result<(), String> {
        use base64::Engine;
        let (prefix, data) = image.split_once(',').ok_or("invalid image")?;
        if !matches!(
            prefix,
            "data:image/jpeg;base64" | "data:image/png;base64" | "data:image/webp;base64"
        ) || base64::engine::general_purpose::STANDARD
            .decode(data)
            .is_err()
        {
            return Err("invalid image".into());
        }
        if self
            .store
            .get(problem, id)
            .is_some_and(|v| !v.is_null() && v.as_str() != Some(image))
        {
            return Err("source id already used".into());
        }
        self.store.set(problem, id, json!(image))
    }

    pub(super) fn record_repeat(
        &self,
        library: &mut Library,
        prior: &Answer,
        mut source: Source,
    ) -> Result<(), String> {
        if let Some(image) = source.image.take() {
            self.save_image(&prior.problem, &source.id, &image)?;
        }
        library.repeats.push(Repeat {
            answer: prior.id.clone(),
            source,
        });
        if let Err(e) = self.save(library) {
            library.repeats.pop();
            return Err(e);
        }
        Ok(())
    }

    pub(super) fn previous_view(&self, prior: &Answer, current: &Source) -> Option<Source> {
        let sequence = current.desktop.as_ref()?.sequence;
        let mut previous = prior
            .sources
            .iter()
            .rev()
            .find(|s| {
                s.desktop
                    .as_ref()
                    .is_some_and(|press| press.sequence < sequence)
            })?
            .clone();
        if previous.kind == "image" {
            previous.image = self
                .store
                .get(&prior.problem, &previous.id)
                .and_then(|v| v.as_str().map(str::to_owned));
        }
        Some(previous)
    }
}

pub(super) fn same_view(previous: &Source, current: &Source) -> bool {
    previous.kind == current.kind
        && previous.ax() == current.ax()
        && previous.image == current.image
}

pub(super) fn correction(sources: &[Source], source: &Source) -> bool {
    let Some(press) = &source.desktop else {
        return false;
    };
    let Some(document) = source.ax() else {
        return false;
    };
    let index = insertion_point(sources, press.sequence);
    let adjacent = [
        sources[..index].iter().rev().find(|s| s.desktop.is_some()),
        sources.get(index),
    ];
    adjacent
        .into_iter()
        .flatten()
        .filter_map(Source::ax)
        .any(|ax| ax.single_edit(document))
}

fn insertion_point(sources: &[Source], sequence: u64) -> usize {
    sources
        .iter()
        .position(|s| s.desktop.as_ref().is_some_and(|p| p.sequence > sequence))
        .unwrap_or(sources.len())
}

pub(super) fn insert(sources: &mut Vec<Source>, source: Source) {
    let index = source.desktop.as_ref().map_or(sources.len(), |press| {
        insertion_point(sources, press.sequence)
    });
    sources.insert(index, source);
}
