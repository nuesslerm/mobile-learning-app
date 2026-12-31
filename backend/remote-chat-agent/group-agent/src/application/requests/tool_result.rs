use serde_json::{json, Value};

/// An MCP `tools/call` result with `body` as its text.
pub(crate) fn content(body: String, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": body}], "isError": is_error})
}

pub(super) fn allow(input: &Value) -> Value {
    content(json!({"behavior": "allow", "updatedInput": input}).to_string(), false)
}

pub(super) fn deny(why: &str, interrupt: bool) -> Value {
    let mut answer = json!({"behavior": "deny", "message": why});
    if interrupt {
        answer["interrupt"] = json!(true);
    }
    content(answer.to_string(), false)
}
