//! Packing: programs written out earlier leave as one upload, with the short programs that run them from it.
use super::{failed, Design, Failure};
use serde_json::{json, Value};
use std::path::Path;
use use_case::blocking::{Handler, Message};

const A_PROGRAM: &str = "name the scripts as wf design script, structure, sheet or tokens wrote them";
const A_DIRECTORY: &str = "give --out a directory that can be written";

/// Programs written out earlier, packed as one upload with the short programs that run them from it.
pub struct PackPrograms<'a> {
    pub programs: &'a [&'a Path],
    pub out: &'a Path,
}

impl Message for PackPrograms<'_> {
    type Output = Value;
    type Error = Failure;
}

impl Handler<PackPrograms<'_>> for Design {
    fn handle(&mut self, ask: PackPrograms<'_>) -> Result<Value, Failure> {
        let PackPrograms { programs, out } = ask;
        let mut named = Vec::new();
        for (at, file) in programs.iter().enumerate() {
            let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("script");
            named.push((format!("{:02}-{stem}", at + 1), self.canvas.handed(file, A_PROGRAM)?));
        }
        if named.iter().any(|(_, program)| program.trim().is_empty()) {
            return Err(failed("a script to pack is empty", A_PROGRAM));
        }
        let package = self.canvas.pack(&named, &[])?;
        let [upload, open, all, close] = [package.file, "open.js", "all.js", "close.js"].map(|name| out.join(name));
        self.canvas.hand_over(&package.upload, &upload, A_DIRECTORY)?;
        self.canvas.hand_over(&package.open, &open, A_DIRECTORY)?;
        self.canvas.hand_over(&package.all, &all, A_DIRECTORY)?;
        self.canvas.hand_over(&package.close, &close, A_DIRECTORY)?;
        let mut runs = Vec::new();
        for (((name, _), run), of) in named.iter().zip(&package.runs).zip(programs) {
            let script = out.join(format!("{name}.js"));
            self.canvas.hand_over(run, &script, A_DIRECTORY)?;
            runs.push(json!({ "script": script, "of": of, "chars": run.chars().count() }));
        }
        Ok(json!({ "package": upload, "type": package.kind, "bytes": package.upload.len(), "open": open, "runs": runs, "all": all, "close": close }))
    }
}
