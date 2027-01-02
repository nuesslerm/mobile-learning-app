//! A use case and the one way to run it. `application/` declares a [`Message`] and its [`Handler`]; the composition root binds the
//! handler into a [`UseCase`], and whatever calls the use case holds that. Running it opens the span `app.<Message>`
//! (`libraries/logging/spans.json`), so every use case is traced and none of them names a span.
mod application;
#[cfg(feature = "testing")]
pub mod testing;

pub use application::{blocking, Handler, Message, UseCase};
