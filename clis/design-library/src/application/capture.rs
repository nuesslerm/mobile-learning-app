use super::ports::Shown;
use super::{Design, Failure};
use serde_json::{json, Value};
use std::path::Path;
use use_case::blocking::{Handler, Message};

/// One skin's declared states captured from the showcase.
pub struct CaptureStates<'a> {
    pub shown: Shown<'a>,
    pub skin: &'a str,
    pub out: &'a Path,
}

impl Message for CaptureStates<'_> {
    type Output = Value;
    type Error = Failure;
}

impl Handler<CaptureStates<'_>> for Design {
    fn handle(&mut self, ask: CaptureStates<'_>) -> Result<Value, Failure> {
        let CaptureStates { shown, skin, out } = ask;
        let (captured, layers) = self.showcase.capture(&shown, skin, out)?;
        Ok(json!({ "skin": skin, "out": out, "states": captured.len(), "captured": captured, "layers": layers }))
    }
}
