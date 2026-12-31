//! Packing: programs written out earlier leave as one upload, with the short programs that run them from it.
use super::ports::Canvas;
use super::{failed, Failure};
use serde_json::{json, Value};
use std::path::Path;

const A_PROGRAM: &str = "name the scripts as wf design script, structure, sheet or tokens wrote them";
const A_DIRECTORY: &str = "give --out a directory that can be written";

pub fn pack(canvas: &dyn Canvas, programs: &[&Path], out: &Path) -> Result<Value, Failure> {
    let mut named = Vec::new();
    for (at, file) in programs.iter().enumerate() {
        let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("script");
        named.push((format!("{:02}-{stem}", at + 1), canvas.handed(file, A_PROGRAM)?));
    }
    if named.iter().any(|(_, program)| program.trim().is_empty()) {
        return Err(failed("a script to pack is empty", A_PROGRAM));
    }
    let package = canvas.pack(&named)?;
    let (upload, open, close) = (out.join(package.file), out.join("open.js"), out.join("close.js"));
    canvas.hand_over(&package.upload, &upload, A_DIRECTORY)?;
    canvas.hand_over(&package.open, &open, A_DIRECTORY)?;
    canvas.hand_over(&package.close, &close, A_DIRECTORY)?;
    let mut runs = Vec::new();
    for (((name, _), run), of) in named.iter().zip(&package.runs).zip(programs) {
        let script = out.join(format!("{name}.js"));
        canvas.hand_over(run, &script, A_DIRECTORY)?;
        runs.push(json!({ "script": script, "of": of, "chars": run.chars().count() }));
    }
    Ok(json!({ "package": upload, "type": package.kind, "bytes": package.upload.len(), "open": open, "runs": runs, "close": close }))
}
