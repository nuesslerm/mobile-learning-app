use serde::Deserialize;

/// A cookie as the browser daemon reports it; only the two fields the rule reads.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
}

/// The `document.cookie`-format string the backend's session route expects, built from `LEETCODE_SESSION` and `csrftoken`;
/// `None` when either is missing, so an incomplete session is never pushed.
pub fn session_cookie_header(cookies: &[Cookie]) -> Option<String> {
    let session = cookies.iter().find(|c| c.name == "LEETCODE_SESSION")?;
    let csrf = cookies.iter().find(|c| c.name == "csrftoken")?;
    Some(format!("LEETCODE_SESSION={}; csrftoken={}", session.value, csrf.value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(name: &str, value: &str) -> Cookie {
        Cookie { name: name.into(), value: value.into() }
    }

    #[test]
    fn given_both_session_cookies_when_the_header_is_built_then_it_lists_them_in_the_backends_order() {
        let cookies = [cookie("csrftoken", "c"), cookie("other", "x"), cookie("LEETCODE_SESSION", "s")];
        assert_eq!(session_cookie_header(&cookies).as_deref(), Some("LEETCODE_SESSION=s; csrftoken=c"));
    }

    #[test]
    fn given_no_csrf_token_when_the_header_is_built_then_an_incomplete_session_is_not_pushed() {
        assert_eq!(session_cookie_header(&[cookie("LEETCODE_SESSION", "s")]), None);
    }

    #[test]
    fn given_no_session_cookie_when_the_header_is_built_then_nothing_is_returned() {
        assert_eq!(session_cookie_header(&[cookie("csrftoken", "c")]), None);
    }
}
