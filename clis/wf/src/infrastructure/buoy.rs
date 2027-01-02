//! `wf buoy`: Buoy's tools called from the shell, with no MCP client in between.
//!
//! The Buoy MCP server (`@buoy-gg/mcp`, the version pinned in `.agents/config/mcps.json`) is the only door to Buoy's device tools
//! (`list_devices`, `run_flow`, `screen_recording`, ...). A session's MCP connection can be stale or unadmitted with nothing to
//! reconnect from the shell, so this spawns its own server over stdio, speaks JSON-RPC to it, prints one JSON line and stops it.
//! The server looks for the license key in its environment and in `.env*` files of its project folder: that folder is the app's
//! (`frontend/mla-tamagui`), where `EXPO_PUBLIC_BUOY_KEY` lives. Steps and open items: docs/runbooks/buoy.md.
use regex::Regex;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use wf_kit::args::{parse_spec, Positional, Spec};

const DEFAULT_WAIT_MS: u64 = 6_000;
const DEFAULT_TIMEOUT_MS: u64 = 120_000;
const START_TIMEOUT: Duration = Duration::from_secs(90);

pub fn run(args: &[String]) -> Option<i32> {
    let (sub, rest) = args.split_first()?;
    match sub.as_str() {
        "start" => start(rest),
        "tools" => session(rest, Request::Tools),
        "devices" => session(rest, Request::Call("list_devices".into(), json!({}))),
        "doctor" => session(rest, Request::Call("buoy_doctor".into(), json!({}))),
        "call" => {
            let spec = Spec { values: &["wait-ms", "timeout-ms"], positional: Positional::AtMost(2), ..Spec::NONE };
            let p = parse_spec(rest, &spec)?;
            let tool = p.positional.first()?.clone();
            let arguments = match p.positional.get(1) {
                Some(text) => match serde_json::from_str::<Value>(text) {
                    Ok(value) if value.is_object() => value,
                    _ => return fail(2, "the arguments are not a JSON object", "pass them as one JSON object: wf buoy call run_flow '{\"steps\":[...]}'"),
                },
                None => json!({}),
            };
            run_request(&p, Request::Call(tool, arguments))
        }
        _ => None,
    }
}

fn start(args: &[String]) -> Option<i32> {
    let project = wf_kit::root::repo_root().join("frontend/mla-tamagui");
    let mut metro = Command::new(project.join("node_modules/.bin/expo"));
    metro.arg("start").args(args).current_dir(project);
    let disabled = matches!(std::env::var("EXPO_PUBLIC_BUOY").as_deref(), Ok("off"))
        || args.iter().any(|arg| matches!(arg.as_str(), "--web" | "-w"));
    if disabled {
        metro.env("EXPO_PUBLIC_BUOY", "off").env("EXPO_PUBLIC_BUOY_KEY", "");
    } else {
        let configured = std::env::var("BUOY_LICENSE_KEY").ok().filter(|value| !value.trim().is_empty());
        let key = configured.or_else(|| secrets::secret("BUOY_LICENSE_KEY").ok().flatten());
        let Some(key) = key.filter(|value| !value.trim().is_empty()) else {
            return fail(1, "BUOY_LICENSE_KEY is required for native development with Buoy",
                "Restore BUOY_LICENSE_KEY in the vault, or set EXPO_PUBLIC_BUOY=off for a Buoy-free session.");
        };
        metro.env("EXPO_PUBLIC_BUOY_KEY", key.trim());
    }
    match waits::status(&mut metro, std::time::Duration::MAX) {
        Ok(status) => Some(status.code().unwrap_or(1)),
        Err(_) => fail(1, "Could not start Expo", "Check pnpm and the app dependencies."),
    }
}

enum Request {
    Tools,
    Call(String, Value),
}

fn session(args: &[String], request: Request) -> Option<i32> {
    let spec = Spec { values: &["wait-ms", "timeout-ms"], positional: Positional::None, ..Spec::NONE };
    let p = parse_spec(args, &spec)?;
    run_request(&p, request)
}

fn run_request(p: &wf_kit::args::Parsed, request: Request) -> Option<i32> {
    let number = |name: &str, default: u64| p.val(name).map(|v| v.parse::<u64>()).transpose().map(|v| v.unwrap_or(default));
    let (Ok(wait_ms), Ok(timeout_ms)) = (number("wait-ms", DEFAULT_WAIT_MS), number("timeout-ms", DEFAULT_TIMEOUT_MS)) else {
        return fail(2, "--wait-ms and --timeout-ms take whole milliseconds", "e.g. --wait-ms 10000");
    };
    let started = Instant::now();
    let label = match &request {
        Request::Tools => "tools".to_string(),
        Request::Call(tool, _) => tool.clone(),
    };
    let mut server = match Server::start() {
        Ok(server) => server,
        Err(why) => return fail(1, &why, "docs/runbooks/buoy.md"),
    };
    // The server admits the account asynchronously after it starts: a call made at once can answer "no devices" for that reason alone.
    waits::pace("the server to admit the account", Duration::from_millis(wait_ms));
    let outcome = match request {
        Request::Tools => server.request("tools/list", json!({}), Duration::from_millis(timeout_ms)).map(tools_summary),
        Request::Call(tool, arguments) => server
            .request("tools/call", json!({ "name": tool, "arguments": arguments }), Duration::from_millis(timeout_ms))
            .and_then(call_summary),
    };
    let stderr = server.stop();
    let ms = started.elapsed().as_millis() as u64;
    match outcome {
        Ok(result) => {
            println!("{}", json!({ "ok": true, "command": "buoy", "tool": label, "ms": ms, "result": result }));
            Some(0)
        }
        Err(why) => {
            println!("{}", json!({ "ok": false, "command": "buoy", "tool": label, "ms": ms, "error": why, "server": stderr, "next": "wf buoy doctor; docs/runbooks/buoy.md" }));
            Some(1)
        }
    }
}

fn fail(code: i32, error: &str, next: &str) -> Option<i32> {
    println!("{}", json!({ "ok": false, "command": "buoy", "error": error, "next": next }));
    Some(code)
}

/// The text parts of a tool answer: the first one is the tool's own JSON (or text), the rest are notices the server adds.
fn call_summary(result: Value) -> Result<Value, String> {
    let parts: Vec<Value> = result["content"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["text"].as_str())
                .map(|text| serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string())))
                .collect()
        })
        .unwrap_or_default();
    if result["isError"].as_bool() == Some(true) {
        return Err(parts.first().map(|part| part.to_string()).unwrap_or_else(|| "the tool answered with an error".into()));
    }
    Ok(match parts.as_slice() {
        [] => result,
        [one] => one.clone(),
        [first, rest @ ..] => json!({ "result": first, "notices": rest }),
    })
}

fn tools_summary(result: Value) -> Value {
    let tools: Vec<Value> = result["tools"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|tool| json!({ "name": tool["name"], "description": tool["description"].as_str().unwrap_or("").lines().next().unwrap_or("") }))
                .collect()
        })
        .unwrap_or_default();
    json!({ "count": tools.len(), "tools": tools })
}

struct Server {
    child: Child,
    lines: Receiver<String>,
    stderr: Receiver<String>,
    next_id: u64,
}

impl Server {
    fn start() -> Result<Server, String> {
        let root = wf_kit::root::repo_root();
        let package = pinned_package(&root)?;
        let project = root.join("frontend/mla-tamagui");
        let mut child = waits::spawn(toolchain::packages::published(&package)
            .current_dir(&project)
            .env("BUOY_PROJECT_DIR", &project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()))
            .map_err(|error| format!("cannot start {package}: {error}"))?;
        let lines = forward(BufReader::new(child.stdout.take().ok_or("no stdout")?));
        let stderr = forward(BufReader::new(child.stderr.take().ok_or("no stderr")?));
        let mut server = Server { child, lines, stderr, next_id: 0 };
        server.request(
            "initialize",
            json!({ "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "wf-buoy", "version": "1" } }),
            START_TIMEOUT,
        )?;
        server.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok(server)
    }

    fn send(&mut self, message: &Value) -> Result<(), String> {
        let stdin = self.child.stdin.as_mut().ok_or("the server's input is closed")?;
        writeln!(stdin, "{message}").and_then(|_| stdin.flush()).map_err(|error| format!("cannot write to the server: {error}"))
    }

    fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
                    if message["id"] != json!(id) {
                        continue;
                    }
                    return match message.get("error") {
                        Some(error) => Err(error["message"].as_str().unwrap_or("the server refused the request").to_string()),
                        None => Ok(message["result"].clone()),
                    };
                }
                Err(RecvTimeoutError::Timeout) => return Err(format!("no answer to {method} in {} ms", timeout.as_millis())),
                Err(RecvTimeoutError::Disconnected) => return Err(format!("the server stopped before answering {method}")),
            }
        }
    }

    /// Stops the server and returns the last lines it wrote to stderr.
    fn stop(mut self) -> Vec<String> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let mut tail: Vec<String> = self.stderr.try_iter().collect();
        let keep = tail.len().saturating_sub(5);
        tail.drain(..keep);
        tail
    }
}

fn forward<R: BufRead + Send + 'static>(reader: R) -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in reader.lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    receiver
}

/// `@buoy-gg/mcp@<version>`, the one the agents' MCP configs pin: the shell uses the same server version the sessions do.
fn pinned_package(root: &std::path::Path) -> Result<String, String> {
    let path = root.join(".agents/config/mcps.json");
    let text = std::fs::read_to_string(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let pin = Regex::new(r"@buoy-gg/mcp@[0-9][0-9A-Za-z.\-]*").map_err(|error| error.to_string())?;
    pin.find(&text).map(|found| found.as_str().to_string()).ok_or_else(|| format!("{} pins no @buoy-gg/mcp version", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_two_text_parts_when_summarised_then_the_first_is_the_result_and_the_rest_are_notices() {
        let answer = json!({ "content": [{ "type": "text", "text": "{\"devices\":[]}" }, { "type": "text", "text": "not from the user" }] });
        let summary = call_summary(answer).unwrap();
        assert_eq!(summary, json!({ "result": { "devices": [] }, "notices": ["not from the user"] }));
    }

    #[test]
    fn given_an_error_answer_when_summarised_then_it_fails_with_the_tools_message() {
        let answer = json!({ "isError": true, "content": [{ "type": "text", "text": "needs Pro" }] });
        assert_eq!(call_summary(answer), Err("\"needs Pro\"".to_string()));
    }

    #[test]
    fn given_a_tool_list_when_summarised_then_each_tool_keeps_its_first_description_line() {
        let list = json!({ "tools": [{ "name": "list_devices", "description": "Lists apps.\nMore." }] });
        assert_eq!(tools_summary(list), json!({ "count": 1, "tools": [{ "name": "list_devices", "description": "Lists apps." }] }));
    }
}
