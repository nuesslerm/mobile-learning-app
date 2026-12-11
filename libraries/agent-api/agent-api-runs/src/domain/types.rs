use agent_api_proto::{GroupName, Method, ParamError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const GROUP: GroupName = GroupName::new("agent.runs");

/// One prompt down the ladder.
pub const RUNS_ASK: Method = Method::new(GROUP, "runs.ask");

/// Every method of the group.
pub const METHODS: &[Method] = &[RUNS_ASK];

/// The executor actions each method may ask: `runs.ask` runs at the service and asks none.
pub const ACTIONS: &[(Method, &[&str])] = &[(RUNS_ASK, &[])];

pub mod code {
    /// The shared cooldown ledger of the ladder could not be read or written.
    pub const LEDGER_UNAVAILABLE: &str = "LEDGER_UNAVAILABLE";

    pub const ALL: [&str; 1] = [LEDGER_UNAVAILABLE];
}

/// A file of a run that names no cwd: text, or `content_base64` for a binary one (a screenshot).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_base64: Option<String>,
}

/// `runs.ask`: the prompt, and how and where to run it. Every field but `prompt` is optional and means what it does for `POST /runs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskParams {
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<AskFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

impl AskParams {
    pub fn parse(params: &Value) -> Result<AskParams, ParamError> {
        let params = if params.is_null() { json!({}) } else { params.clone() };
        let p: AskParams = serde_json::from_value(params).map_err(|e| ParamError(e.to_string()))?;
        if p.prompt.trim().is_empty() {
            return Err(ParamError("prompt is required".to_string()));
        }
        for file in p.files.iter().flatten() {
            if file.path.trim().is_empty() {
                return Err(ParamError("a file needs a path".to_string()));
            }
            if file.content.is_some() == file.content_base64.is_some() {
                return Err(ParamError(format!("file {:?} takes exactly one of content and content_base64", file.path)));
            }
        }
        Ok(p)
    }
}

/// The run as the service reports it (its text, the model that answered, the rungs tried, the cost), whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskResult {
    pub run: Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fixtures;
    use agent_api_proto::Request;

    #[test]
    fn given_the_recorded_exchanges_when_checked_against_the_contract_then_the_method_has_a_success_and_a_refusal_and_the_params_and_result_read() {
        // Given the recorded exchanges of the group
        let recorded = fixtures();
        // Then there is one file per method, and no more
        assert_eq!(recorded.iter().map(|f| f.method.as_str()).collect::<Vec<_>>(), METHODS.iter().map(|m| m.name()).collect::<Vec<_>>());
        for fixture in &recorded {
            let method = fixture.method.as_str();
            // And each has an exchange that succeeds and one that is refused
            assert!(fixture.exchanges.iter().any(|e| e.succeeds()) && fixture.exchanges.iter().any(|e| !e.succeeds()), "{method}");
            for exchange in &fixture.exchanges {
                let what = format!("{method}: {}", exchange.name);
                Request::from_value(&exchange.request).unwrap_or_else(|_| panic!("{what}: not a request"));
                assert_eq!(exchange.request["method"].as_str(), Some(method), "{what}");
                assert!(exchange.actions.is_empty(), "{what}: runs.ask asks no executor");
                if exchange.succeeds() {
                    assert_eq!(AskParams::parse(&exchange.request["params"]).map(drop), Ok(()), "{what}");
                    serde_json::from_value::<AskResult>(exchange.response["result"].clone()).unwrap_or_else(|e| panic!("{what}: {e}"));
                } else {
                    let code = exchange.response["error"]["code"].as_str().unwrap();
                    assert!(code::ALL.contains(&code) || code == "INVALID_PARAMS", "{what}: {code}");
                    if code == "INVALID_PARAMS" {
                        assert_eq!(AskParams::parse(&exchange.request["params"]).unwrap_err().0, exchange.response["error"]["message"].as_str().unwrap(), "{what}");
                    }
                }
            }
        }
    }
}
