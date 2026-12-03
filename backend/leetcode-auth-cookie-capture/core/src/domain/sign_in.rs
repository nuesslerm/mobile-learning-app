use serde_json::Value;

/// Whether LeetCode's `globalData { userStatus { isSignedIn } }` reply says the person is signed in.
pub fn is_signed_in(reply: &Value) -> bool {
    reply.pointer("/data/userStatus/isSignedIn").and_then(Value::as_bool).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_a_signed_in_reply_when_checked_then_the_person_is_signed_in() {
        assert!(is_signed_in(&json!({ "data": { "userStatus": { "isSignedIn": true } } })));
    }

    #[test]
    fn given_an_anonymous_reply_when_checked_then_the_person_is_not_signed_in() {
        assert!(!is_signed_in(&json!({ "data": { "userStatus": { "isSignedIn": false } } })));
    }

    #[test]
    fn given_a_reply_without_the_status_when_checked_then_the_person_is_not_signed_in() {
        assert!(!is_signed_in(&json!({ "errors": ["boom"] })));
    }
}
