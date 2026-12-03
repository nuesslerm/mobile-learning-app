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

const SCHEMA: &str = "conductor-cassette-inventory/1";

fn compare(commands: &BTreeMap<String, Counts>, baseline: &Path) -> Result<Value, String> {
    let source = File::open(baseline).map_err(|error| error.to_string())?;
    let report: Value = serde_json::from_reader(BufReader::new(source)).map_err(|error| error.to_string())?;
    if report["schema"] != SCHEMA || report["ok"] != true {
        return Err("Expected a successful Conductor cassette inventory as the baseline".into());
    }
    let mut previous = BTreeMap::new();
    for row in report["commands"].as_array().ok_or("Missing baseline commands")? {
        let name = row["command"].as_str().ok_or("Missing baseline command name")?;
        let shapes = row["mapperShapes"].as_object().ok_or("Missing baseline mapper shapes")?;
        if shapes.values().any(|count| !count.as_u64().is_some_and(|n| n > 0)) {
            return Err("Invalid baseline mapper shape count".into());
        }
        if previous.insert(name, shapes).is_some() {
            return Err("Duplicate baseline command".into());
        }
    }

    let mut new_commands = Vec::new();
    let mut new_shapes = Vec::new();
    let mut unsupported = Vec::new();
    for (name, counts) in commands {
        let prior = previous.get(name.as_str());
        if prior.is_none() {
            new_commands.push(name);
        }
        for (&shape, &invokes) in &counts.shapes {
            if !prior.is_some_and(|shapes| shapes.contains_key(shape)) {
                new_shapes.push(json!({"command": name, "shape": shape, "invokes": invokes}));
            }
        }
        if let Some(invokes) = counts.shapes.get("unsupported") {
            unsupported.push(json!({"command": name, "invokes": invokes}));
        }
    }
    let only_in_baseline: Vec<_> = previous.keys().filter(|name| !commands.contains_key(**name)).collect();
    Ok(json!({"newCommands": new_commands, "onlyInBaseline": only_in_baseline,
              "newMapperShapes": new_shapes, "unsupportedCommands": unsupported}))
}

pub fn inventory(path: &Path, baseline: Option<&Path>) -> Result<Value, String> {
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
    let comparison = baseline.map(|path| compare(&commands, path)).transpose()?;
    let commands = commands.into_iter().map(|(command, counts)| json!({
        "command": command, "invokes": counts.invokes, "successfulReplies": counts.success,
        "errorReplies": counts.errors, "unanswered": counts.invokes - counts.success - counts.errors,
        "mapperShapes": counts.shapes,
    })).collect::<Vec<_>>();
    let mut report = json!({"ok":true,"schema":SCHEMA,"commands":commands});
    if let Some(comparison) = comparison {
        report["comparison"] = comparison;
    }
    Ok(report)
}
