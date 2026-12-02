//! `Host` is the process-wide part (runtime id, the areas, the table, the ports); a `Connection` is one authenticated socket's dispatcher.
use crate::domain::area::{Area, Ctx, Kind, Out, Subscriptions};
use crate::domain::ports::{AgentApi, HostInfo, Principals};
use crate::domain::table::{Entry, Table};
use crate::domain::wire::{self, Failure};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub struct Host {
    pub runtime_id: String,
    areas: Vec<Box<dyn Area>>,
    table: Table,
    agent: Arc<dyn AgentApi>,
    principals: Arc<dyn Principals>,
    info: HostInfo,
    subscription_seq: AtomicU64,
    connections: AtomicU64,
}

impl Host {
    pub fn new(runtime_id: String, areas: Vec<Box<dyn Area>>, agent: Arc<dyn AgentApi>, principals: Arc<dyn Principals>, info: HostInfo) -> Result<Arc<Host>, String> {
        let table = Table::assemble(&areas)?;
        Ok(Arc::new(Host { runtime_id, areas, table, agent, principals, info, subscription_seq: AtomicU64::new(0), connections: AtomicU64::new(0) }))
    }

    pub fn api(&self) -> Value {
        self.table.api(&self.areas)
    }

    pub fn table(&self) -> &Table {
        &self.table
    }

    /// The dispatcher of a socket that proved `device_id` holds `device_token`.
    pub fn connection(self: &Arc<Self>, device_id: &str, device_token: &str, client_capabilities: Vec<String>) -> Connection {
        let n = self.connections.fetch_add(1, Ordering::SeqCst) + 1;
        Connection { host: self.clone(), id: format!("{:016x}", n.wrapping_mul(0x9E37_79B9_7F4A_7C15)), device_id: device_id.to_string(), device_token: device_token.to_string(), client_capabilities, subscriptions: Subscriptions::default() }
    }
}

pub struct Connection {
    host: Arc<Host>,
    id: String,
    device_id: String,
    device_token: String,
    client_capabilities: Vec<String>,
    subscriptions: Subscriptions,
}

impl Connection {
    /// Sixteen hex digits, the shape of the pinned host's connection ids, which its stream ids embed.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn client_capabilities(&self) -> &[String] {
        &self.client_capabilities
    }

    pub fn open_streams(&self) -> usize {
        self.subscriptions.len()
    }

    /// Answers one request frame with the frames to send, in order (the answer, then what streams queued meanwhile).
    pub fn on_message(&mut self, text: &str) -> Vec<String> {
        Self::text_only(self.on_message_out(text))
    }

    fn text_only(frames: Vec<Out>) -> Vec<String> {
        frames.into_iter().filter_map(|f| if let Out::Text(t) = f { Some(t) } else { None }).collect()
    }

    /// `on_message` with binary frames kept, in emission order.
    pub fn on_message_out(&mut self, text: &str) -> Vec<Out> {
        let host = self.host.clone();
        let runtime_id = host.runtime_id.as_str();
        let mut frames: Vec<Out> = Vec::new();
        let span = tracing::info_span!("orca.rpc.invalid", otel.name = tracing::field::Empty, api.outcome = "invalid").entered();
        let request = match wire::parse(text) {
            Ok(r) => r,
            Err(unparsed) => return vec![Out::Text(wire::failure(&unparsed.0, runtime_id, &unparsed.1).to_string())],
        };
        let entry = host.table.get(&request.method);
        let method = if entry.is_some() { request.method.as_str() } else { "unknown" };
        span.record("otel.name", tracing::field::display(format_args!("orca.rpc.{method}")));
        span.record("api.outcome", "denied");
        if request.device_token.as_deref().is_some_and(|t| t != self.device_token) {
            return vec![Out::Text(wire::failure(&request.id, runtime_id, &Failure::new(wire::UNAUTHORIZED, "Device token mismatch")).to_string())];
        }
        if !host.principals.still_paired(&self.device_id, &self.device_token) {
            return vec![Out::Text(wire::failure(&request.id, runtime_id, &Failure::new(wire::UNAUTHORIZED, "Invalid device token")).to_string())];
        }
        let reply = match entry {
            None => Err(Failure::new(wire::METHOD_NOT_FOUND, format!("Unknown method: {}", request.method))),
            Some(Entry::NotOffered { reason, decided_by }) => {
                let mut f = Failure::new(wire::NOT_OFFERED, format!("{} is not offered by this host: {reason}", request.method));
                f.data = Some(serde_json::json!({"decidedBy": decided_by}));
                Err(f)
            }
            Some(Entry::Served { area, kind }) => {
                let area = &host.areas[*area];
                let mut ctx = Ctx {
                    runtime_id,
                    connection_id: &self.id,
                    request_id: &request.id,
                    device_id: &self.device_id,
                    agent: host.agent.as_ref(),
                    agent_handle: host.agent.clone(),
                    host: &host.info,
                    capabilities: host.table.capabilities(),
                    client_capabilities: &mut self.client_capabilities,
                    subscriptions: &mut self.subscriptions,
                    seq: &host.subscription_seq,
                };
                match kind {
                    Kind::Unary => area.call(&mut ctx, &request.method, &request.params).map(Some),
                    Kind::Streaming => area.open(&mut ctx, &request.method, &request.params).map(|sub| {
                        ctx.subscriptions.add(&request.id, sub);
                        None
                    }),
                }
            }
        };
        span.record("api.outcome", if reply.is_ok() { "ok" } else { "refused" });
        match reply {
            Ok(Some(result)) => frames.push(Out::Text(wire::success(&request.id, runtime_id, result).to_string())),
            Ok(None) => {}
            Err(f) => frames.push(Out::Text(wire::failure(&request.id, runtime_id, &f).to_string())),
        }
        frames.extend(self.poll_out());
        frames
    }

    /// What the open streams have queued, as frames; the socket loop calls it between reads.
    pub fn poll(&mut self) -> Vec<String> {
        Self::text_only(self.poll_out())
    }

    /// `poll` with binary frames kept, in emission order.
    pub fn poll_out(&mut self) -> Vec<Out> {
        let flushed = self.subscriptions.flush();
        self.envelope(flushed)
    }

    /// An inbound binary frame: its u32 LE stream id (header offset 4) picks the stream; a frame for no stream is dropped.
    pub fn on_binary(&mut self, frame: &[u8]) -> Vec<Out> {
        let Some(number) = frame.get(4..8).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) else {
            return Vec::new();
        };
        let routed = self.subscriptions.route_binary(number, frame);
        let mut out = self.envelope(routed);
        out.extend(self.poll_out());
        out
    }

    fn envelope(&self, frames: Vec<(String, Out)>) -> Vec<Out> {
        let runtime_id = self.host.runtime_id.as_str();
        frames
            .into_iter()
            .map(|(id, frame)| match frame {
                Out::Text(json) => {
                    let event = serde_json::from_str(&json).unwrap_or(Value::String(json));
                    Out::Text(wire::streaming(&id, runtime_id, event).to_string())
                }
                binary => binary,
            })
            .collect()
    }

    /// The socket closed: every stream ends, with nobody left to hear it.
    pub fn close(&mut self) {
        self.subscriptions.end_all();
    }
}
