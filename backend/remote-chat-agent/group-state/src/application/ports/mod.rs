//! What the state groups call out through.
use serde_json::{Map, Value};

/// Where the values live: the adapter keeps them across restarts.
pub trait StateStore: Send + Sync {
    fn get(&self, scope: &str, key: &str) -> Option<Value>;
    /// Every value of the scope, by key.
    fn scope(&self, scope: &str) -> Map<String, Value>;
    fn set(&self, scope: &str, key: &str, value: Value) -> Result<(), String>;
}
