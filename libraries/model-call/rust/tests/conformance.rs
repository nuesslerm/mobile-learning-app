//! The shared cases of libraries/model-call/cases.json, run against the Rust implementation.
use agent_api_runs::AskParams;
use model_call::{ask_over, Failure, Options, Transport};
use serde_json::Value;
use std::time::Duration;

struct Scripted<'a> {
    script: &'a [Value],
    calls: usize,
}

impl Transport for Scripted<'_> {
    fn attempt(&mut self, _: &AskParams, _: Duration) -> Result<Value, Failure> {
        let step = &self.script[self.calls.min(self.script.len() - 1)];
        self.calls += 1;
        match step.get("error") {
            Some(e) => Err(Failure { code: e["code"].as_str().unwrap().to_string(), message: e["message"].as_str().unwrap().to_string() }),
            None => Ok(step["run"].clone()),
        }
    }
}

#[test]
fn given_the_shared_cases_when_asked_then_each_outcome_is_the_one_the_spec_names() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../cases.json")).expect("cases.json");
    let cases: Vec<Value> = serde_json::from_str(&text).expect("cases.json is a list");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        // Given a scripted service
        let script = case["script"].as_array().unwrap();
        let mut transport = Scripted { script, calls: 0 };
        let options = Options { attempts: case["options"]["attempts"].as_u64().unwrap() as u32, first: Duration::ZERO, longest: Duration::ZERO, ..Options::default() };
        let params = AskParams { prompt: "hi".into(), cwd: None, files: None, shape: None, models: None, cli: None, caller: None, session: None, agent: None, variant: None, title: None, auto: None, attach: None, command: None };
        // When one prompt is asked
        let answer = ask_over(&mut transport, &params, &options);
        // Then the outcome is the case's
        let expect = &case["expect"];
        assert_eq!(transport.calls as u64, expect["calls"].as_u64().unwrap(), "{name}: calls");
        match answer {
            Ok(run) => {
                assert!(expect["ok"].as_bool().unwrap(), "{name}: expected a failure");
                assert_eq!(&run, &expect["run"], "{name}: run");
            }
            Err(f) => {
                assert!(!expect["ok"].as_bool().unwrap(), "{name}: {f}");
                assert_eq!(f.code, expect["code"].as_str().unwrap(), "{name}: code");
                assert_eq!(f.message, expect["message"].as_str().unwrap(), "{name}: message");
            }
        }
    }
}
