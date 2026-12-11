use crate::domain::{self, Ask, DEFAULT_URL};
use agent_api_client::{Client, Config};
use agent_api_runs::{AskParams, RUNS_ASK};
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

const CONNECT: Duration = Duration::from_secs(10);

fn params(ask: &Ask) -> AskParams {
    AskParams {
        prompt: ask.prompt.clone(),
        cwd: ask.cwd.clone(),
        files: None,
        shape: ask.shape.clone(),
        models: (!ask.models.is_empty()).then(|| ask.models.clone()),
        cli: None,
        caller: ask.caller.clone(),
        session: None,
        agent: None,
        variant: None,
        title: None,
        auto: None,
        attach: None,
        command: None,
    }
}

/// One `runs.ask`: the run as the service reports it, or why there is none. Opening the socket and the answer each stop at `deadline`.
pub fn ask(url: &str, bearer: &str, ask: &Ask) -> Result<Value, String> {
    let mut config = Config::new(url, bearer);
    config.call_timeout = ask.deadline;
    config.connect_timeout = CONNECT.min(ask.deadline);
    let mut client = Client::connect(config).map_err(|e| format!("the rca service at {url} could not be opened: {e}"))?;
    let params = serde_json::to_value(params(ask)).map_err(|e| e.to_string())?;
    let answered = client.call(RUNS_ASK, params).map_err(|e| format!("runs.ask: {e}"))?;
    Ok(answered["run"].clone())
}

/// `rca-code ask ...`: prints the answer on stdout. The exit code is 1 on any failure, 0 under `--advisory`, which only says why on stderr.
pub fn run(args: &[String]) -> i32 {
    let mut parsed = match domain::parse(args) {
        Ok(parsed) => parsed,
        Err(why) => {
            eprintln!("rca-code: {why}\n{}", domain::USAGE);
            return 2;
        }
    };
    if parsed.prompt == "-" {
        let mut text = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut text) {
            eprintln!("rca-code: the prompt could not be read from stdin: {e}");
            return if parsed.advisory { 0 } else { 2 };
        }
        parsed.prompt = text;
    }
    let url = parsed.url.clone().or_else(|| std::env::var("RCA_URL").ok().filter(|u| !u.is_empty())).unwrap_or_else(|| DEFAULT_URL.to_string());
    let result = match std::env::var("RCA_BEARER").ok().filter(|b| !b.is_empty()) {
        None => Err("RCA_BEARER is not set (`wf rca bearers mint --label <caller>`)".to_string()),
        Some(bearer) => ask(&url, &bearer, &parsed).and_then(|run| if parsed.json { Ok(run.to_string()) } else { domain::outcome(&run) }),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(why) => {
            eprintln!("rca-code: {why}");
            i32::from(!parsed.advisory)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_an_ask_with_models_and_no_files_when_turned_into_params_then_only_what_was_named_is_sent() {
        let ask = domain::parse(&["--model".to_string(), "m1".to_string(), "--caller".to_string(), "ci".to_string(), "hi".to_string()]).unwrap();
        let sent = serde_json::to_value(params(&ask)).unwrap();
        assert_eq!(sent, serde_json::json!({"prompt": "hi", "models": ["m1"], "caller": "ci"}));
    }
}
