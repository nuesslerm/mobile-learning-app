use super::ports::{Showcase, Shown};
use super::Failure;
use serde_json::{json, Value};
use std::path::Path;

pub fn capture(showcase: &dyn Showcase, shown: &Shown, skin: &str, out: &Path) -> Result<Value, Failure> {
    let (captured, layers) = showcase.capture(shown, skin, out)?;
    Ok(json!({ "skin": skin, "out": out, "states": captured.len(), "captured": captured, "layers": layers }))
}
