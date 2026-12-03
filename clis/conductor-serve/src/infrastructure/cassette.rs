use crate::domain::{
    operation::{classify, Operation},
    setup::CheckoutScript,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Default)]
struct Counts {
    invokes: usize,
    success: usize,
    errors: usize,
    shapes: BTreeMap<&'static str, usize>,
}

pub fn inventory(path: &Path) -> Result<Value, String> {
    let source = File::open(path).map_err(|error| error.to_string())?;
    let mut commands: BTreeMap<String, Counts> = BTreeMap::new();
    for (index, line) in BufReader::new(source).lines().enumerate() {
        let line = line.map_err(|error| error.to_string())?;
        let row: Value = serde_json::from_str(&line).map_err(|error| format!("Interaction {}: {error}", index + 1))?;
        let steps = row["steps"].as_array().ok_or("Missing interaction steps")?;
        match row["op"].as_str() {
            Some("http") => continue,
            Some("ws") => (),
            _ => return Err(format!("Unknown interaction protocol on line {}", index + 1)),
        }
        let mut pending = HashMap::new();
        for step in steps {
            let frame = &step["payload"];
            match (step["dir"].as_str(), frame["type"].as_str()) {
                (Some("c2s"), Some("invoke")) => {
                    let name = frame["cmd"].as_str().ok_or("Missing native command name")?;
                    let id = frame["id"].as_i64().ok_or("Missing native invoke ID")?;
                    if pending.insert(id, name).is_some() {
                        return Err("Duplicate outstanding native invoke ID".into());
                    }
                    let counts = commands.entry(name.to_string()).or_default();
                    counts.invokes += 1;
                    let shape = match classify(frame) {
                        Ok(Operation::Native) if CheckoutScript::parse(frame).is_some() => "conditionalCheckout",
                        Ok(Operation::Native) => "delegated",
                        Ok(_) => "mapped",
                        Err(_) => "unsupported",
                    };
                    *counts.shapes.entry(shape).or_default() += 1;
                }
                (Some("s2c"), Some("response")) => {
                    let Some(name) = frame["id"].as_i64().and_then(|id| pending.remove(&id)) else { continue };
                    let counts = commands.get_mut(name).expect("recorded invoke");
                    match frame["ok"].as_bool() {
                        Some(true) => counts.success += 1,
                        Some(false) => counts.errors += 1,
                        None => return Err("Missing native response outcome".into()),
                    }
                }
                _ => (),
            }
        }
    }
    let commands = commands.into_iter().map(|(command, counts)| json!({
        "command": command, "invokes": counts.invokes, "successfulReplies": counts.success,
        "errorReplies": counts.errors, "unanswered": counts.invokes - counts.success - counts.errors,
        "mapperShapes": counts.shapes,
    })).collect::<Vec<_>>();
    Ok(json!({"ok":true,"schema":"conductor-cassette-inventory/1","commands":commands}))
}
