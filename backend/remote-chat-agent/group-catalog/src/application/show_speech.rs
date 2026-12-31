use super::ports::Speech;
use agent_api_catalog::SpeechStatusResult;
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Says which speech engine the service has, if any.
pub struct ShowSpeech;

impl Message for ShowSpeech {
    type Output = SpeechStatusResult;
    type Error = Infallible;
}

pub struct ShowSpeechHandler {
    speech: Arc<dyn Speech>,
}

impl ShowSpeechHandler {
    pub fn new(speech: Arc<dyn Speech>) -> Self {
        Self { speech }
    }
}

impl Handler<ShowSpeech> for ShowSpeechHandler {
    async fn handle(&self, _: ShowSpeech) -> Result<SpeechStatusResult, Infallible> {
        Ok(match self.speech.engine() {
            Some(engine) => SpeechStatusResult { available: true, engine },
            None => SpeechStatusResult { available: false, engine: "none".into() },
        })
    }
}
