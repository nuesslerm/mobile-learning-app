//! Span names and attribute keys of `libraries/logging/spans.json`, the contract shared with the TypeScript tracing library.

pub const LLM_CHAT: &str = "llm.chat";
pub const ATTR_INFERENCE_KIND: &str = "openinference.span.kind";
pub const ATTR_MODEL: &str = "llm.model_name";
pub const UI_FCP: &str = "ui.fcp";
pub const UI_LCP: &str = "ui.lcp";

pub const ATTR_USE_CASE: &str = "app.use_case";
pub const ATTR_OUTCOME: &str = "app.outcome";
pub const ATTR_DB_STORE: &str = "db.store";
pub const ATTR_DB_OPERATION: &str = "db.operation";
pub const ATTR_HTTP_METHOD: &str = "http.request.method";
pub const ATTR_HTTP_ROUTE: &str = "http.route";
pub const ATTR_SCREEN: &str = "screen";
pub const ATTR_ROUTE: &str = "route";
pub const ATTR_APP_VERSION: &str = "app.version";
pub const ATTR_UPDATE_GROUP: &str = "update.group";

pub fn app(use_case: &str) -> String {
    format!("app.{use_case}")
}

pub fn db(store: &str, op: &str) -> String {
    format!("db.{store}.{op}")
}

pub fn http_client(method: &str, route: &str) -> String {
    format!("http.client {method} {route}")
}

pub fn http_server(method: &str, route: &str) -> String {
    format!("http.server {method} {route}")
}
