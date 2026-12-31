//! `wf check --complexity`: no Rust function has more than `LIMIT` ways through it. The linter holds the TypeScript code to its own limit.
use crate::domain::complexity::{functions, Function};
use crate::infrastructure::waits::{files, is_test};
use serde_json::{json, Value};
use std::path::Path;

const LIMIT: usize = 30;

pub struct Report {
    pub json: Value,
    pub findings: Vec<String>,
}

fn is_ours(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.ends_with(".rs") && !is_test(file) && !["tests.rs", "testing.rs"].contains(&name) && !["/generated/", "/fixtures/", "/benches/", "/examples/", "/migrations/"].iter().any(|dir| file.contains(dir))
}

type Read = (String, Result<Vec<Function>, String>);

/// Parsing is most of the time this check takes, so the files are shared out over the processors.
fn read_all(root: &Path, files: &[String]) -> Vec<Read> {
    let read = |file: &String| Some((file.clone(), functions(&std::fs::read_to_string(root.join(file)).ok()?)));
    let count = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..count).map(|n| scope.spawn(move || files.iter().skip(n).step_by(count).filter_map(read).collect::<Vec<_>>())).collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("the parser does not panic")).collect()
    })
}

pub fn check(root: &Path) -> Report {
    let mut findings = Vec::new();
    let mut counted: Vec<(String, Function)> = Vec::new();
    let ours: Vec<String> = files(root).into_iter().filter(|file| is_ours(file)).collect();
    for (file, found) in read_all(root, &ours) {
        match found {
            Ok(found) => counted.extend(found.into_iter().map(|function| (file.clone(), function))),
            Err(why) => findings.push(format!("{file}: cannot be read as Rust: {why}")),
        }
    }
    counted.sort_by_key(|(_, function)| std::cmp::Reverse(function.branches));
    let over = |limit: usize| counted.iter().filter(|(_, function)| function.branches > limit).count();
    findings.extend(counted.iter().take_while(|(_, function)| function.branches > LIMIT).map(|(file, function)| {
        format!("{file}:{}: {} has {} ways through it, more than {LIMIT}; give a part of it a name of its own", function.line, function.name, function.branches)
    }));
    Report { json: json!({ "limit": LIMIT, "functions": counted.len(), "over10": over(10), "over15": over(15), "over20": over(20), "findingsTotal": findings.len(), "findings": findings }), findings }
}
