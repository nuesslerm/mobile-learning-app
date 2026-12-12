use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::ops::Deref;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const INTERVAL: Duration = Duration::from_millis(100);
const MAX_CHUNK: usize = 1024 * 1024;

pub struct Traffic {
    schema: &'static str,
    sink: Mutex<Option<Arc<Queue>>>,
    connection: AtomicU64,
}

struct Queue {
    send: SyncSender<Record>,
    dropped: AtomicU64,
}

struct Record {
    connection: Connection,
    protocol: &'static str,
    direction: &'static str,
    bytes: Vec<u8>,
    part: usize,
    last: bool,
    at_ms: u64,
}

#[derive(Clone, Copy)]
struct Connection {
    id: u64,
    peer: Option<SocketAddr>,
    local: Option<SocketAddr>,
}

impl Record {
    fn json(&self, schema: &'static str) -> Value {
        let mut row = json!({
            "schema": schema, "event": "traffic", "atMs": self.at_ms,
            "connection": self.connection.id, "peer": self.connection.peer, "local": self.connection.local,
            "protocol": self.protocol, "direction": self.direction,
            "part": self.part, "last": self.last, "bytes": self.bytes.len()
        });
        match std::str::from_utf8(&self.bytes) {
            Ok(text) => row["text"] = json!(text),
            Err(_) => row["base64"] = json!(STANDARD.encode(&self.bytes)),
        }
        row
    }
}

impl Traffic {
    pub fn attached(&self) -> bool {
        self.sink.lock().unwrap().is_some()
    }

    fn emit(
        &self,
        connection: Connection,
        protocol: &'static str,
        direction: &'static str,
        bytes: &[u8],
    ) {
        let Some(queue) = self.sink.lock().unwrap().clone() else {
            return;
        };
        let at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let total = bytes.len().div_ceil(MAX_CHUNK).max(1);
        for part in 0..total {
            let chunk = &bytes[part * MAX_CHUNK..bytes.len().min((part + 1) * MAX_CHUNK)];
            if queue
                .send
                .try_send(Record {
                    connection,
                    protocol,
                    direction,
                    bytes: chunk.to_vec(),
                    part,
                    last: part + 1 == total,
                    at_ms,
                })
                .is_err()
            {
                queue
                    .dropped
                    .fetch_add((total - part) as u64, Ordering::Relaxed);
                break;
            }
        }
    }
}

pub struct Tap {
    pub traffic: Arc<Traffic>,
    pub socket: PathBuf,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Tap {
    pub fn open(dir: &Path, schema: &'static str) -> io::Result<Self> {
        DirBuilder::new().mode(0o700).create(dir)?;
        let socket = dir.join("traffic.sock");
        let listener = match UnixListener::bind(&socket).and_then(|listener| {
            listener.set_nonblocking(true)?;
            Ok(listener)
        }) {
            Ok(listener) => listener,
            Err(error) => {
                let _ = fs::remove_file(&socket);
                let _ = fs::remove_dir(dir);
                return Err(error);
            }
        };
        let traffic = Arc::new(Traffic {
            schema,
            sink: Mutex::new(None),
            connection: AtomicU64::new(0),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let own = Arc::clone(&traffic);
        let done = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !done.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut client, _)) => {
                        if client.set_nonblocking(false).is_ok() {
                            let _ = follow(&mut client, &own, &done);
                            *own.sink.lock().unwrap() = None;
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        thread::park_timeout(Duration::from_millis(20))
                    }
                    Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            traffic,
            socket,
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.socket);
        if let Some(dir) = self.socket.parent() {
            let _ = fs::remove_dir(dir);
        }
    }
}

fn line(client: &mut UnixStream, row: Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(&row)?;
    bytes.push(b'\n');
    let deadline = Instant::now() + INTERVAL;
    let mut unwritten = bytes.as_slice();
    while !unwritten.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        client.set_write_timeout(Some(remaining))?;
        let sent = client.write(unwritten)?;
        if sent == 0 {
            return Err(ErrorKind::WriteZero.into());
        }
        unwritten = &unwritten[sent..];
    }
    Ok(())
}

fn follow(client: &mut UnixStream, traffic: &Traffic, stop: &AtomicBool) -> io::Result<()> {
    client.set_read_timeout(Some(Duration::from_millis(1)))?;
    let schema = traffic.schema;
    let (send, receive) = mpsc::sync_channel::<Record>(32);
    let queue = Arc::new(Queue {
        send,
        dropped: AtomicU64::new(0),
    });
    *traffic.sink.lock().unwrap() = Some(Arc::clone(&queue));
    line(client, json!({"schema": schema, "event": "ready"}))?;
    while !stop.load(Ordering::Acquire) {
        let next = receive.recv_timeout(INTERVAL);
        let dropped = queue.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            line(
                client,
                json!({"schema": schema, "event": "gap", "dropped": dropped}),
            )?;
        }
        match next {
            Ok(row) => line(client, row.json(schema))?,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => match client.read(&mut [0]) {
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                _ => return Ok(()),
            },
        }
    }
    Ok(())
}

pub fn open(dir: Option<&Path>, schema: &'static str) -> io::Result<Option<Tap>> {
    dir.map(|dir| Tap::open(dir, schema)).transpose()
}

struct Observation {
    traffic: Arc<Traffic>,
    connection: Connection,
}

impl Observation {
    fn new(traffic: Arc<Traffic>, peer: Option<SocketAddr>, local: Option<SocketAddr>) -> Self {
        let id = traffic.connection.fetch_add(1, Ordering::Relaxed) + 1;
        Self {
            traffic,
            connection: Connection { id, peer, local },
        }
    }

    fn emit(&self, protocol: &'static str, direction: &'static str, bytes: &[u8]) {
        self.traffic
            .emit(self.connection, protocol, direction, bytes);
    }
}

pub struct Stream {
    inner: TcpStream,
    traffic: Option<Observation>,
    http: bool,
    client: bool,
}

impl Stream {
    pub fn new(inner: TcpStream, traffic: Option<Arc<Traffic>>) -> Self {
        let traffic = traffic.map(|traffic| {
            Observation::new(traffic, inner.peer_addr().ok(), inner.local_addr().ok())
        });
        Self {
            inner,
            traffic,
            http: true,
            client: false,
        }
    }

    pub fn client(inner: TcpStream, traffic: Option<Arc<Traffic>>) -> Self {
        Self {
            client: true,
            ..Self::new(inner, traffic)
        }
    }

    pub fn upgraded(&mut self) {
        self.http = false;
    }

    pub fn attached(&self) -> bool {
        self.traffic
            .as_ref()
            .is_some_and(|observation| observation.traffic.attached())
    }

    pub fn message(&self, direction: &'static str, message: &tungstenite::Message) {
        match message {
            tungstenite::Message::Text(text) => self.emit("websocket", direction, text.as_bytes()),
            tungstenite::Message::Binary(bytes) => self.emit("websocket.binary", direction, bytes),
            _ => {}
        }
    }

    fn emit(&self, protocol: &'static str, direction: &'static str, bytes: &[u8]) {
        if let Some(observation) = &self.traffic {
            observation.emit(protocol, direction, bytes);
        }
    }
}

impl Deref for Stream {
    type Target = TcpStream;
    fn deref(&self) -> &TcpStream {
        &self.inner
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        if self.http && n != 0 {
            self.emit(
                "http",
                if self.client { "response" } else { "request" },
                &buf[..n],
            );
        }
        Ok(n)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        if self.http && n != 0 {
            self.emit(
                "http",
                if self.client { "request" } else { "response" },
                &buf[..n],
            );
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(feature = "async-traffic")]
pub mod asynchronous;
