use crate::conductor::application::ports::Agent;
use agent_api_client::Client;
use agent_api_proto::Method;
use serde_json::Value;

pub struct Rca(pub Client);

impl Agent for Rca {
    fn call(&mut self, method: Method, params: Value) -> Result<Value, String> {
        self.0
            .call(method, params)
            .map_err(|error| error.to_string())
    }
}
