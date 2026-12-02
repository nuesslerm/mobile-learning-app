//! An `Area` is what one mapping crate registers: its served methods, its not-offered rows and the code that answers them. The core knows no
//! method; the composition root hands it the areas and the table is assembled from what they declare.
use crate::domain::ports::{AgentApi, HostInfo};
use crate::domain::wire::{self, Failure};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Unary,
    Streaming,
}

#[derive(Debug, Clone, Copy)]
pub struct Method {
    pub name: &'static str,
    pub kind: Kind,
}

/// A row the owner decided not to offer: it answers `not_offered` with the reason, never `method_not_found`.
#[derive(Debug, Clone, Copy)]
pub struct NotOffered {
    pub name: &'static str,
    pub reason: &'static str,
    pub decided_by: &'static str,
}

/// One outbound frame of a stream: the event JSON to wrap in a streaming envelope, or a binary frame sent as is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Text(String),
    Binary(Vec<u8>),
}

fn texts(events: Vec<Value>) -> Vec<Out> {
    events.into_iter().map(|e| Out::Text(e.to_string())).collect()
}

/// An open stream. `poll` returns the events since the last call (the first call includes the opening ones); `end` the closing ones.
pub trait Subscription: Send {
    fn id(&self) -> &str;
    fn acknowledge(&mut self, _sequence: u32) -> bool { false }
    fn poll(&mut self) -> Vec<Value>;
    fn end(&mut self) -> Vec<Value>;
    /// `poll` with binary frames allowed, in emission order.
    fn poll_out(&mut self) -> Vec<Out> {
        texts(self.poll())
    }
    fn end_out(&mut self) -> Vec<Out> {
        texts(self.end())
    }
    /// The numeric stream id the phone puts in binary frame headers, when this stream has one.
    fn number(&self) -> Option<u32> {
        None
    }
    /// An inbound binary frame addressed to this stream.
    fn on_binary(&mut self, _frame: &[u8]) -> Vec<Out> {
        Vec::new()
    }
}

struct Active {
    request_id: String,
    sub: Box<dyn Subscription>,
    ending: bool,
}

/// The streams of one connection, ended with it.
#[derive(Default)]
pub struct Subscriptions {
    active: Vec<Active>,
}

impl Subscriptions {
    pub(crate) fn add(&mut self, request_id: &str, sub: Box<dyn Subscription>) {
        self.active.push(Active { request_id: request_id.to_string(), sub, ending: false });
    }

    pub fn acknowledge(&mut self, id: &str, sequence: u32) -> bool {
        self.active.iter_mut().find(|a| !a.ending && a.sub.id() == id).is_some_and(|a| a.sub.acknowledge(sequence))
    }

    /// Marks the stream to end on the next flush; false when this connection has no such stream.
    pub fn cancel(&mut self, subscription_id: &str) -> bool {
        match self.active.iter_mut().find(|a| !a.ending && a.sub.id() == subscription_id) {
            Some(a) => {
                a.ending = true;
                true
            }
            None => false,
        }
    }

    /// Marks the stream opened by request `request_id` to end; false when it already ended or was replaced.
    pub fn cancel_request(&mut self, request_id: &str) -> bool {
        match self.active.iter_mut().find(|a| !a.ending && a.request_id == request_id) {
            Some(a) => {
                a.ending = true;
                true
            }
            None => false,
        }
    }

    /// Marks every stream whose id is `prefix` or `prefix:<more>` to end; how many there were.
    pub fn cancel_prefix(&mut self, prefix: &str) -> usize {
        let child = format!("{prefix}:");
        let mut n = 0;
        for a in self.active.iter_mut().filter(|a| !a.ending && (a.sub.id() == prefix || a.sub.id().starts_with(&child))) {
            a.ending = true;
            n += 1;
        }
        n
    }

    /// Every stream's pending frames as `(request id, frame)`, and the ended streams' closing frames, which drop them.
    pub(crate) fn flush(&mut self) -> Vec<(String, Out)> {
        let mut out = Vec::new();
        for a in &mut self.active {
            let events = if a.ending { a.sub.end_out() } else { a.sub.poll_out() };
            out.extend(events.into_iter().map(|e| (a.request_id.clone(), e)));
        }
        self.active.retain(|a| !a.ending);
        out
    }

    /// Hands an inbound binary frame to the stream numbered `stream_number`; nothing when this connection has none.
    pub fn route_binary(&mut self, stream_number: u32, frame: &[u8]) -> Vec<(String, Out)> {
        match self.active.iter_mut().find(|a| !a.ending && a.sub.number() == Some(stream_number)) {
            Some(a) => a.sub.on_binary(frame).into_iter().map(|o| (a.request_id.clone(), o)).collect(),
            None => Vec::new(),
        }
    }

    pub(crate) fn end_all(&mut self) {
        for a in &mut self.active {
            a.ending = true;
        }
        self.flush();
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }
}

/// What a handler may touch: the connection it answers and the ports. Nothing here outlives the call.
pub struct Ctx<'a> {
    pub runtime_id: &'a str,
    pub connection_id: &'a str,
    /// The id of the request being answered: the phone names a stream it opened by it.
    pub request_id: &'a str,
    pub device_id: &'a str,
    pub agent: &'a dyn AgentApi,
    /// The same port as an owned handle, for a stream that asks rca again after the call returned.
    pub agent_handle: Arc<dyn AgentApi>,
    pub host: &'a HostInfo,
    /// The capabilities the areas advertise, in area order.
    pub capabilities: &'a [String],
    pub client_capabilities: &'a mut Vec<String>,
    pub subscriptions: &'a mut Subscriptions,
    pub(crate) seq: &'a AtomicU64,
}

impl Ctx<'_> {
    /// `<prefix><connection id>-<n>`: ids are counted across connections, so one never repeats within a process.
    pub fn subscription_id(&self, prefix: &str) -> String {
        format!("{prefix}{}-{}", self.connection_id, self.seq.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

impl Ctx<'_> {
    /// A numeric stream id for binary frame headers, unique within the process (same counter as `subscription_id`).
    pub fn stream_number(&self) -> u32 {
        (self.seq.fetch_add(1, Ordering::SeqCst) + 1) as u32
    }
}

pub trait Area: Send + Sync {
    fn name(&self) -> &'static str;
    fn methods(&self) -> &'static [Method];
    fn not_offered(&self) -> &'static [NotOffered] {
        &[]
    }
    /// Capabilities `status.get` advertises because this area serves what they promise.
    fn capabilities(&self) -> &'static [&'static str] {
        &[]
    }
    fn call(&self, ctx: &mut Ctx, method: &str, params: &Value) -> Result<Value, Failure>;
    fn open(&self, _ctx: &mut Ctx, method: &str, _params: &Value) -> Result<Box<dyn Subscription>, Failure> {
        Err(Failure::new(wire::METHOD_NOT_FOUND, format!("Unknown method: {method}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        id: String,
        number: Option<u32>,
        polls: u32,
    }

    impl Fake {
        fn boxed(id: &str, number: Option<u32>) -> Box<dyn Subscription> {
            Box::new(Fake { id: id.into(), number, polls: 0 })
        }
    }

    impl Subscription for Fake {
        fn id(&self) -> &str {
            &self.id
        }
        fn poll(&mut self) -> Vec<Value> {
            self.polls += 1;
            vec![serde_json::json!({ "poll": self.polls })]
        }
        fn end(&mut self) -> Vec<Value> {
            vec![serde_json::json!("end")]
        }
        fn number(&self) -> Option<u32> {
            self.number
        }
        fn on_binary(&mut self, frame: &[u8]) -> Vec<Out> {
            vec![Out::Binary(frame.to_vec())]
        }
    }

    fn two() -> Subscriptions {
        let mut subs = Subscriptions::default();
        subs.add("r1", Fake::boxed("git:a", Some(7)));
        subs.add("r2", Fake::boxed("git:a:child", None));
        subs
    }

    #[test]
    fn given_open_streams_when_they_are_flushed_then_each_yields_its_events_tagged_with_its_request() {
        let mut subs = two();
        let out = subs.flush();
        assert_eq!(out.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(), ["r1", "r2"]);
        assert_eq!(subs.len(), 2);
    }

    #[test]
    fn given_a_cancelled_stream_when_flushed_then_it_sends_its_closing_frames_once_and_is_dropped() {
        let mut subs = two();
        assert!(subs.cancel("git:a"));
        assert!(!subs.cancel("git:a"), "it is already ending");
        let out = subs.flush();
        assert_eq!(out[0], ("r1".to_string(), Out::Text("\"end\"".into())));
        assert_eq!(subs.len(), 1);
        assert!(!subs.cancel_request("r1"));
    }

    #[test]
    fn given_a_prefix_when_streams_are_cancelled_then_the_stream_and_its_colon_children_end_but_a_longer_sibling_does_not() {
        let mut subs = two();
        subs.add("r3", Fake::boxed("git:ab", None));
        assert_eq!(subs.cancel_prefix("git:a"), 2);
        subs.flush();
        assert_eq!(subs.len(), 1);
    }

    #[test]
    fn given_a_binary_frame_when_it_is_routed_then_only_the_stream_with_that_number_gets_it() {
        let mut subs = two();
        assert_eq!(subs.route_binary(7, &[1, 2]), vec![("r1".to_string(), Out::Binary(vec![1, 2]))]);
        assert!(subs.route_binary(9, &[1]).is_empty());
    }

    #[test]
    fn given_open_streams_when_the_connection_ends_then_all_are_closed_and_none_remain() {
        let mut subs = two();
        subs.end_all();
        assert!(subs.is_empty());
    }
}
