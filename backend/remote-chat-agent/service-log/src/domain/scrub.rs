//! What an event may keep: a credential is replaced wherever it stands, and the words around it stay.
use serde_json::{Map, Value};

/// A field that holds a credential is kept out of the tail whatever the call site passed.
fn secret_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    // `prompt_tokens`, `cache_read_tokens`: counts of what a model used, not a credential
    if key.ends_with("_tokens") {
        return false;
    }
    ["token", "secret", "password", "authorization", "cookie", "bearer", "credential", "api_key", "apikey"].iter().any(|word| key.contains(word))
}

const KNOWN_PREFIXES: [&str; 8] = ["sk-", "ghp_", "gho_", "ghs_", "github_pat_", "xox", "AKIA", "eyJ"];

/// A value that carries a credential under a harmless key (an executor's stderr in a `message`) keeps its words and loses the credential: a token with a
/// well-known prefix anywhere in a word, the word after `Bearer` or after a secret-looking name that ends in `:` or `=`, and what follows `=` or `:` inside a word.
fn scrub_text(text: &str) -> String {
    let token_char = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut out = String::with_capacity(text.len());
    let mut hide_next = false;
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end_matches(char::is_whitespace);
        let mut shown = word.to_string();
        for prefix in KNOWN_PREFIXES {
            while let Some(at) = shown.find(prefix).filter(|at| shown[*at..].chars().take_while(|c| token_char(*c)).count() > 8 && !shown[*at..].starts_with("<redacted>")) {
                let len: usize = shown[at..].chars().take_while(|c| token_char(*c)).map(char::len_utf8).sum();
                shown.replace_range(at..at + len, "<redacted>");
            }
        }
        if hide_next && !word.is_empty() {
            shown = "<redacted>".into();
        } else if let Some((name, value)) = word.split_once(['=', ':']).filter(|(name, _)| secret_key(name)) {
            if !value.is_empty() {
                shown = format!("{name}{}<redacted>", &word[name.len()..=name.len()]);
            }
        }
        let named = word.trim_end_matches([':', '=']);
        hide_next = word.eq_ignore_ascii_case("bearer") || (named.len() < word.len() && secret_key(named));
        out.push_str(&shown);
        out.push_str(&piece[word.len()..]);
    }
    out
}

fn scrub(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(scrub_text(text)),
        Value::Array(items) => Value::Array(items.iter().map(scrub).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), if secret_key(k) { Value::String("<redacted>".into()) } else { scrub(v) })).collect()),
        other => other.clone(),
    }
}

/// The fields of an event as the tail keeps them.
pub(crate) fn scrubbed(meta: &[(&str, Value)]) -> Map<String, Value> {
    meta.iter().map(|(k, v)| ((*k).to_string(), if secret_key(k) { Value::String("<redacted>".into()) } else { scrub(v) })).collect()
}

#[cfg(test)]
mod tests {
    use super::scrubbed;
    use serde_json::{json, Value};

    #[test]
    fn given_a_header_a_token_and_a_name_with_its_value_when_scrubbed_then_only_the_credentials_are_replaced() {
        // Given fields whose text carries a bearer header and a prefixed token, and one whose name is a secret's
        let fields = [("why", json!("Authorization: Bearer abc123def456 at https://x:ghp_0123456789abcdef@host")), ("api_token", json!("t")), ("prompt_tokens", json!(3))];
        // When they are scrubbed, Then the words and the count stay
        assert_eq!(Value::Object(scrubbed(&fields)), json!({"why": "Authorization: <redacted> <redacted> at https://x:<redacted>@host", "api_token": "<redacted>", "prompt_tokens": 3}));
    }
}
