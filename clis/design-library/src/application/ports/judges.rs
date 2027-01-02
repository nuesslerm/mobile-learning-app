use crate::application::Failure;
use serde_json::Value;
use std::path::Path;

/// A model that can look at a picture, and the subscription it runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct Judge {
    pub model: String,
    pub subscription: String,
}

/// What a judge is asked, with the pictures its words name as PNG in base 64.
pub struct Question {
    pub prompt: String,
    pub pictures: [(&'static str, String); 2],
}

/// The vision models the subscriptions offer, and the record of what they said.
pub trait Judges: Sync {
    /// Those a ladder may try on its own, the cheapest first.
    fn offered(&self) -> Result<Vec<Judge>, Failure>;
    /// What the model answered, or why it did not.
    fn ask(&self, judge: &Judge, question: &Question) -> Result<String, String>;
    /// What an earlier run recorded; nothing where there is no record yet.
    fn recorded(&self, file: &Path) -> Result<Option<Value>, Failure>;
    fn record(&self, file: &Path, verdicts: &Value) -> Result<(), Failure>;
}
