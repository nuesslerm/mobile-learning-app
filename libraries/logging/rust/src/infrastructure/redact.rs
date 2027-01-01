//! Service boundary for loading credentials. Matching and scrubbing live in the pure crate.
pub use telemetry_model::redact::{key_is_sensitive, REDACTED};
#[derive(Debug, Default)]
pub struct Redactor(telemetry_model::redact::Redactor);

impl Redactor {
    /// The values of the environment variables whose names look like secrets, plus `extra`.
    pub fn from_env(extra: impl IntoIterator<Item = String>) -> Self {
        Self::from_values(std::env::vars().filter(|(name, _)| key_is_sensitive(name)).map(|(_, value)| value).chain(extra))
    }

    pub fn from_values(values: impl IntoIterator<Item = String>) -> Self {
        Self(telemetry_model::redact::Redactor::from_values(values))
    }
}

impl std::ops::Deref for Redactor {
    type Target = telemetry_model::redact::Redactor;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
