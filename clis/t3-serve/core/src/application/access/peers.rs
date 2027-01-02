//! `peerLinks.*`: links from this environment to other T3 environments. t3 serve holds none and makes none (a link needs this server to sign in
//! at a peer's `/mcp`, which rca's agents never do), so the list is empty, an unlink removes nothing, a link is refused as disabled and no agent
//! ever asks for one, so no request exists to answer.
use crate::application::core::Core;
use crate::application::failure::QueryFailure;
use serde_json::{Value, json};
use std::convert::Infallible;
use t3_contracts::wire;
use use_case::blocking::{Handler, Message};

fn text<'a>(payload: &'a Value, key: &str) -> Result<&'a str, QueryFailure> {
    payload.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| QueryFailure::Defect(format!("Expected a non-empty string at [\"{key}\"]")))
}

pub struct ListPeers;

impl Message for ListPeers {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<ListPeers> for Core {
    fn handle(&mut self, ListPeers: ListPeers) -> Result<Value, Infallible> {
        Ok(json!({"links": []}))
    }
}

pub struct UnlinkPeer<'a>(pub &'a Value);

impl Message for UnlinkPeer<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<UnlinkPeer<'_>> for Core {
    fn handle(&mut self, UnlinkPeer(payload): UnlinkPeer<'_>) -> Result<Value, QueryFailure> {
        let environment = text(payload, "environmentId")?;
        self.log("peer.unlink.none", &[("environment", environment.to_string())]);
        Ok(json!({"removed": false}))
    }
}

impl Core {
    pub(crate) fn peer_links_link(&self, payload: &Value) -> QueryFailure {
        for key in ["url", "pairingCode"] {
            if let Err(defect) = text(payload, key) {
                return defect;
            }
        }
        if payload["access"].is_null() {
            return QueryFailure::Defect("Expected the access to link with at [\"access\"]".into());
        }
        self.log("peer.link.disabled", &[]);
        QueryFailure::Error(json!({"_tag": "PeerLinkError", "reason": "disabled", "message": "Linked environments is off on this machine. Turn it on in Settings → Labs."}))
    }

    pub(crate) fn peer_links_answer(&self, payload: &Value) -> QueryFailure {
        for key in ["threadId", "turnItemId"] {
            if let Err(defect) = text(payload, key) {
                return defect;
            }
        }
        if !matches!(payload["answer"]["type"].as_str(), Some("link" | "use-existing" | "decline")) {
            return QueryFailure::Defect("Expected the answer to be link, use-existing or decline at [\"answer\"]".into());
        }
        let thread = payload["threadId"].as_str().unwrap_or_default();
        self.log("peer.answer.unknown", &[("thread", thread.to_string())]);
        if !self.thread_is_held(thread) {
            return QueryFailure::Error(wire::thread_missing_error("PeerLinkRequestError", thread, json!({"reason": "load_failed"})));
        }
        QueryFailure::Error(json!({"_tag": "PeerLinkRequestError", "reason": "not_found", "message": "This link request no longer exists."}))
    }
}
