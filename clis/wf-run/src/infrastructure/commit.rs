use crate::domain::{self, Engine, Outcome, Reader, Request};
use crate::infrastructure::engine;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

const PARALLEL: usize = 4;

/// Keeps what the targets print until it is known whether anyone needs it.
fn keep(printed: Arc<Mutex<Vec<u8>>>) -> Reader {
    Box::new(move |mut output| {
        let mut chunk = [0; 8192];
        while let Ok(read @ 1..) = output.read(&mut chunk) {
            printed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).extend_from_slice(&chunk[..read]);
        }
    })
}

pub fn run(root: &Path, files: &[String]) -> Result<Vec<Outcome>, String> {
    let engine = engine::open(root, PARALLEL);
    let graph = engine.targets()?;
    domain::declared(&graph)?;
    let ids: Vec<String> = domain::before_commit(&graph, files).iter().map(|selected| selected.target.id.clone()).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let printed = Arc::new(Mutex::new(Vec::new()));
    let outcomes = engine.run(Request { ids: &ids, staged: true, reader: Some(keep(printed.clone())), ..Default::default() });
    if outcomes.as_ref().map_or(true, |outcomes| outcomes.iter().any(|outcome| !outcome.passed)) {
        eprintln!("{}", String::from_utf8_lossy(&printed.lock().unwrap_or_else(std::sync::PoisonError::into_inner)));
    }
    outcomes
}
