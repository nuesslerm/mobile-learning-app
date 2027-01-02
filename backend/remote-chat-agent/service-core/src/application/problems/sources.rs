//! The captures of a problem as the store keeps them.
use crate::domain::library::{Library, Repeat};
use crate::domain::problem::{Answer, Source};
use serde_json::json;
use super::Problems;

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
