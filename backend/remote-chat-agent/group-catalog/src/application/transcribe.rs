use super::ports::{Clock, Refusal, Speech};
use agent_api_catalog::{code, SpeechTranscribeParams, SpeechTranscribeResult};
use agent_api_proto::code as proto_code;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Writes down the words of one recording.
pub struct Transcribe(pub SpeechTranscribeParams);

impl Message for Transcribe {
    type Output = SpeechTranscribeResult;
    type Error = Refusal;
}

pub struct TranscribeHandler {
    clock: Arc<dyn Clock>,
    speech: Arc<dyn Speech>,
}

impl TranscribeHandler {
    pub fn new(clock: Arc<dyn Clock>, speech: Arc<dyn Speech>) -> Self {
        Self { clock, speech }
    }
}

impl Handler<Transcribe> for TranscribeHandler {
    async fn handle(&self, Transcribe(p): Transcribe) -> Result<SpeechTranscribeResult, Refusal> {
        let bytes = STANDARD.decode(p.audio.trim()).map_err(|_| Refusal::new(proto_code::INVALID_PARAMS, "`audio` is not base64"))?;
        if self.speech.engine().is_none() {
            return Err(Refusal::new(code::SPEECH_UNAVAILABLE, "the service has no speech engine"));
        }
        let started = self.clock.now_ms();
        let text = self.speech.transcribe(bytes, p.format()).await.map_err(|e| Refusal::new(code::SPEECH_UNAVAILABLE, e))?;
        Ok(SpeechTranscribeResult { text, took_ms: self.clock.now_ms().saturating_sub(started) })
    }
}
