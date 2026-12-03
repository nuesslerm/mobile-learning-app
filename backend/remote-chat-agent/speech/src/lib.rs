//! The speech-to-text adapter of the service: `Speech` implements the `SpeechToText` port over the engine the environment names.


mod infrastructure;

pub use infrastructure::speech::{resolve_engine, Engine, Speech};
