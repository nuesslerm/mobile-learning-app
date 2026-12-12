//! The shared cases of libraries/waits/cases.json, run against the Rust implementation.
use std::time::Duration;

use serde_json::Value;
use waits::{output_with_input, parse_duration, retry, status, wait_until, Backoff};

fn cases() -> Vec<Value> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../cases.json")).expect("cases.json");
    serde_json::from_str(&text).expect("cases.json is a list")
}

#[test]
fn given_the_shared_cases_when_run_then_each_outcome_is_the_one_the_spec_names() {
    for case in cases() {
        // Given a scripted probe or operation, the last entry repeating
        let name = case["name"].as_str().unwrap();
        if case["op"] == "duration" {
            let parsed = parse_duration(case["text"].as_str().unwrap());
            let expect = &case["expect"];
            assert_eq!(parsed.is_some(), expect["ok"].as_bool().unwrap(), "{name}");
            if let Some(ms) = expect["ms"].as_u64() {
                assert_eq!(parsed.unwrap().as_millis() as u64, ms, "{name}");
            }
            continue;
        }
        if case["op"] == "output" || case["op"] == "status" {
            let argv: Vec<&str> = case["argv"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
            let within = Duration::from_millis(case["withinMs"].as_u64().unwrap());
            let mut command = std::process::Command::new(argv[0]);
            command.args(&argv[1..]);
            let expect = &case["expect"];
            let ran = if case["op"] == "output" {
                output_with_input(&mut command, case["input"].as_str().map(str::as_bytes), within).map(|o| (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string()))
            } else {
                status(&mut command, within).map(|s| (s.code(), String::new(), String::new()))
            };
            assert_eq!(ran.is_ok(), expect["ok"].as_bool().unwrap(), "{name}");
            match ran {
                Ok((code, stdout, stderr)) => {
                    if let Some(want) = expect["code"].as_i64() {
                        assert_eq!(code.map(i64::from), Some(want), "{name}: code");
                    }
                    if let Some(want) = expect["stdout"].as_str() {
                        assert_eq!(stdout, want, "{name}: stdout");
                    }
                    if let Some(want) = expect["stderr"].as_str() {
                        assert_eq!(stderr, want, "{name}: stderr");
                    }
                    if let Some(want) = expect["stdoutBytes"].as_u64() {
                        assert_eq!(stdout.len() as u64, want, "{name}: stdout bytes");
                    }
                }
                Err(e) => {
                    if let Some(want) = expect["message"].as_str() {
                        assert_eq!(e.to_string(), want, "{name}: message");
                    }
                }
            }
            continue;
        }
        let what = case["what"].as_str().unwrap();
        let script: Vec<i64> = case["script"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
        let mut calls = 0usize;
        let mut next = || {
            calls += 1;
            script[(calls - 1).min(script.len() - 1)]
        };

        // When it is run
        let (ok, message) = if case["op"] == "until" {
            let within = Duration::from_millis(case["withinMs"].as_u64().unwrap());
            match wait_until(what, within, || (next() == 0).then_some(())) {
                Ok(()) => (true, String::new()),
                Err(missed) => (false, missed.to_string()),
            }
        } else {
            let policy = Backoff { first: Duration::from_millis(case["firstMs"].as_u64().unwrap()), longest: Duration::from_millis(case["longestMs"].as_u64().unwrap()), attempts: case["attempts"].as_u64().unwrap() as u32 };
            match retry(what, policy, || match next() {
                0 => Ok(()),
                code => Err(code),
            }) {
                Ok(()) => (true, String::new()),
                Err(exhausted) => (false, exhausted.to_string()),
            }
        };

        // Then it matches what the case expects
        let expect = &case["expect"];
        assert_eq!(ok, expect["ok"].as_bool().unwrap(), "{name}");
        if let Some(want) = expect["calls"].as_u64() {
            assert_eq!(calls as u64, want, "{name}: calls");
        }
        if let Some(want) = expect["message"].as_str() {
            assert_eq!(message, want, "{name}: message");
        }
    }
}
