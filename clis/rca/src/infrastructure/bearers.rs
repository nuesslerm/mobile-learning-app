//! `wf rca bearers mint|list|revoke`: the device bearers of the rca service's agent API socket (`/agent/v1/socket`), administered with the
//! service secret over the tailnet like the service's other operator verbs (`wf rca sessions rm`). A bearer is minted once, shown once, and
//! kept by the service as a digest; it opens the socket and nothing else. Every verb prints one JSON object: `{ok: true, ...}` or
//! `{ok: false, error, next}` with exit 1; a malformed line exits 2.
use crate::infrastructure::rca_client;
use serde_json::{json, Value};
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const TIMEOUT: Duration = Duration::from_secs(60);
const MINT: Spec = Spec { values: &["label"], positional: Positional::None, ..Spec::NONE };
const LIST: Spec = Spec { positional: Positional::None, ..Spec::NONE };
const REVOKE: Spec = Spec { positional: Positional::Exactly(1), ..Spec::NONE };

/// What a mint tells its reader to do with the token it prints.
const STORE_IT: &str = "store the token now, it is not shown again: create it in the vault under the key of the app that holds it (T3_RCA_BEARER for wf t3 serve); wf rca bearers revoke <id> ends it";

/// `wf rca bearers <verb> ...`: the words after `bearers`.
pub fn run(rest: &[String]) -> Option<i32> {
    let (verb, more) = rest.split_first()?;
    match verb.as_str() {
        "mint" => {
            let parsed = parse_spec(more, &MINT)?;
            let Some(label) = parsed.val("label").map(str::trim).filter(|l| !l.is_empty()) else {
                wf_kit::wf_err!("wf rca bearers mint: --label <name> is required");
                return Some(2);
            };
            let body = json!({ "label": label });
            Some(ask("mint", "POST", "/agent/v1/bearers", Some(body), 201, |answer| json!({"ok": true, "id": answer["id"], "label": answer["label"], "createdAt": answer["createdAt"], "token": answer["token"], "next": STORE_IT})))
        }
        "list" => {
            parse_spec(more, &LIST)?;
            Some(ask("list", "GET", "/agent/v1/bearers", None, 200, |answer| json!({"ok": true, "bearers": answer["bearers"]})))
        }
        "revoke" => {
            let parsed = parse_spec(more, &REVOKE)?;
            let id = parsed.positional.first()?;
            let path = format!("/agent/v1/bearers/{}", cli_http::encode_uri_component(id));
            Some(ask("revoke", "DELETE", &path, None, 200, |answer| json!({"ok": true, "revoked": answer["revoked"]})))
        }
        _ => None,
    }
}

/// `wf rca pair --service`: a five-minute single-use code a device redeems at `POST /agent/v1/pair/redeem` for its own bearer.
pub fn invite() -> i32 {
    ask("invite", "POST", "/agent/v1/pair/invites", Some(json!({})), 201, |answer| json!({"ok": true, "code": answer["code"], "expiresAt": answer["expiresAt"], "next": "the device posts {code} to /agent/v1/pair/redeem and keeps the token it gets back"}))
}

/// One request to the service: its answer shaped by `shown` when its status is `expected`, else the failure that names what to do.
fn ask(verb: &str, method: &str, path: &str, body: Option<Value>, expected: u16, shown: impl Fn(&Value) -> Value) -> i32 {
    match rca_client::send(method, path, body.as_ref(), TIMEOUT) {
        Ok(answered) if answered.status == expected => {
            println!("{}", shown(&answered.body));
            0
        }
        Ok(answered) => {
            let reason = answered.body["error"].as_str().unwrap_or("no reason given");
            let next = match answered.status {
                401 => "the service refused the service secret: CHAT_AGENT_API_SECRET must be the running service's",
                404 => "wf rca bearers list shows the ids that exist",
                _ => "see the service's log (wf vm logs remote-chat-agent)",
            };
            fail(verb, json!({"ok": false, "error": reason, "status": answered.status, "code": answered.body["code"], "next": next}))
        }
        Err(why) => fail(verb, json!({"ok": false, "error": why, "next": "bring the tailnet up (wf vm net up) and check the service (wf vm logs remote-chat-agent)"})),
    }
}

fn fail(verb: &str, answer: Value) -> i32 {
    wf_kit::logfmt::mcp("error", "rca", &format!("wf rca bearers {verb} failed"), &[("error", answer["error"].as_str().unwrap_or_default().to_string())]);
    println!("{answer}");
    1
}

fn deliver_reader_invite(show: bool) -> Result<Value, String> {
    use std::{io::{IsTerminal, Write}, process::{Command, Stdio}};
    if show && !std::io::stderr().is_terminal() {
        return Err("Use --show in an interactive terminal to keep the pairing code out of logs".into());
    }
    let home = std::env::home_dir().ok_or("home directory unavailable")?;
    let port = std::fs::read_to_string(home.join(".local/state/rca/reader-port"))
        .map_err(|_| "no local Reader deployment configured")?;
    let answer = rca_client::reader_invite(port.trim().parse().map_err(|_| "invalid local Reader port")?)?;
    if answer.status != 201 {
        return Err(format!("Reader refused pairing ({})", answer.status));
    }
    let invitation = reader_text(&answer.body)?;
    if show {
        writeln!(std::io::stderr(), "Reader address and one-use code (5 minutes)\n{invitation}")
            .map_err(|_| "could not display the invitation")?;
        return Ok(json!({"ok":true,"copied":false,"server":answer.body["url"],"expiresAt":answer.body["expiresAt"]}));
    }
    let mut child = waits::spawn(Command::new("/usr/bin/pbcopy").stdin(Stdio::piped())).map_err(|e| e.to_string())?;
    let write = child.stdin.take().ok_or("clipboard unavailable")?.write_all(invitation.as_bytes());
    let status = match waits::wait_until("copy Reader invitation", Duration::from_secs(5), || child.try_wait().transpose()) {
        Ok(status) => status.map_err(|e| e.to_string())?,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("clipboard timed out".into());
        }
    };
    if !status.success() || write.is_err() {
        return Err("could not copy the invitation".into());
    }
    Ok(json!({"ok":true,"copied":true,"server":answer.body["url"],"expiresAt":answer.body["expiresAt"]}))
}

fn reader_text(body: &Value) -> Result<String, String> {
    let url = body["url"].as_str().filter(|s| s.starts_with("https://") && !s.contains(char::is_whitespace)).ok_or("Reader needs an HTTPS AGENT_PUBLIC_URL")?;
    let code = body["code"].as_str().filter(|s| !s.is_empty() && !s.contains(char::is_whitespace)).ok_or("missing invitation")?;
    Ok(format!("{url}\n{code}"))
}

pub fn reader_invite(show: bool) -> i32 {
    match deliver_reader_invite(show) {
        Ok(value) => { println!("{value}"); 0 }
        Err(error) => fail("reader", json!({"ok":false,"error":error,"next":"Check the local Reader service and its pairing configuration."})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_a_reader_invitation_when_copied_then_only_the_https_url_and_code_are_included() {
        let reply = json!({"url":"https://reader.invalid","code":"123456","token":"ignored"});
        assert_eq!(reader_text(&reply).unwrap(), "https://reader.invalid\n123456");
        assert!(reader_text(&json!({"url":"http://localhost","code":"123456"})).is_err());
    }
}
