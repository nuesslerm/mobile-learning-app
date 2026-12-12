use std::time::Duration;

pub const DEFAULT_URL: &str = "ws://remote-chat-agent-prod:8787";
pub const DEFAULT_DEADLINE: Duration = Duration::from_secs(90);
pub const USAGE: &str = "Usage: rca-code ask [--url ws://HOST:PORT] [--deadline 90s] [--shape S] [--model M]... [--caller NAME] [--cwd DIR] [--json] [--advisory] PROMPT|-\n\
RCA_URL and RCA_BEARER (a device bearer: `wf rca bearers mint --label <caller>`) stand in for --url and the bearer; the prompt `-` is read from stdin.";

#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub url: Option<String>,
    pub deadline: Duration,
    pub shape: Option<String>,
    pub models: Vec<String>,
    pub caller: Option<String>,
    pub cwd: Option<String>,
    pub json: bool,
    pub advisory: bool,
    pub prompt: String,
}

/// The command line after `ask`; `Err` is the sentence to print.
pub fn parse(args: &[String]) -> Result<Ask, String> {
    let mut ask = Ask { url: None, deadline: DEFAULT_DEADLINE, shape: None, models: Vec::new(), caller: None, cwd: None, json: false, advisory: false, prompt: String::new() };
    let mut prompt: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or(format!("{flag} takes a value"));
        match arg.as_str() {
            "--url" => ask.url = Some(value("--url")?),
            "--deadline" => ask.deadline = {
                let text = value("--deadline")?;
                waits::parse_duration(&text).ok_or(format!("--deadline: {text:?} is not a duration (500ms, 30s, 2m, 1h)"))?
            },
            "--shape" => ask.shape = Some(value("--shape")?),
            "--model" => ask.models.push(value("--model")?),
            "--caller" => ask.caller = Some(value("--caller")?),
            "--cwd" => ask.cwd = Some(value("--cwd")?),
            "--json" => ask.json = true,
            "--advisory" => ask.advisory = true,
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            text if prompt.is_none() => prompt = Some(text.to_string()),
            _ => return Err("one prompt only".to_string()),
        }
    }
    ask.prompt = prompt.ok_or("a prompt is required".to_string())?;
    Ok(ask)
}

/// What the run answered, as the text to print: the output of a run that passed, or why it did not.
pub fn outcome(run: &serde_json::Value) -> Result<String, String> {
    if run["ok"].as_bool() == Some(true) {
        return Ok(run["output"]["text"].as_str().unwrap_or_default().to_string());
    }
    let why = run["reason"].as_str().unwrap_or("the run did not pass");
    let last = run["lastOutput"]["text"].as_str().unwrap_or_default();
    Err(if last.is_empty() { why.to_string() } else { format!("{why}: {last}") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn given_every_option_when_parsed_then_each_lands_in_its_field() {
        let ask = parse(&args(&["--deadline", "2m", "--shape", "judge:text", "--model", "a", "--model", "b", "--caller", "ci", "--cwd", "/w", "--json", "--advisory", "hello"])).unwrap();
        assert_eq!((ask.deadline, ask.shape.as_deref(), ask.models.clone(), ask.caller.as_deref(), ask.cwd.as_deref(), ask.json, ask.advisory, ask.prompt.as_str()), (Duration::from_secs(120), Some("judge:text"), vec!["a".to_string(), "b".to_string()], Some("ci"), Some("/w"), true, true, "hello"));
    }

    #[test]
    fn given_a_missing_prompt_an_unknown_option_or_a_bad_deadline_when_parsed_then_the_sentence_names_it() {
        assert_eq!(parse(&args(&[])).unwrap_err(), "a prompt is required");
        assert_eq!(parse(&args(&["--bogus", "p"])).unwrap_err(), "unknown option --bogus");
        assert_eq!(parse(&args(&["p", "q"])).unwrap_err(), "one prompt only");
        assert!(parse(&args(&["--deadline", "soon", "p"])).unwrap_err().starts_with("--deadline: "));
    }

    #[test]
    fn given_a_run_that_passed_or_not_when_read_then_the_text_or_the_reason_comes_back() {
        assert_eq!(outcome(&json!({"ok": true, "output": {"text": "hi"}})), Ok("hi".to_string()));
        assert_eq!(outcome(&json!({"ok": false, "reason": "ladder-exhausted", "lastOutput": {"text": "cap"}})), Err("ladder-exhausted: cap".to_string()));
        assert_eq!(outcome(&json!({"ok": false})), Err("the run did not pass".to_string()));
    }
}
