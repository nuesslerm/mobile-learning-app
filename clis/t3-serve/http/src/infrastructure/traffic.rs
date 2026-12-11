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
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SCHEMA: &str = "t3-traffic/1";
const INTERVAL: Duration = Duration::from_millis(100);
const MAX_CHUNK: usize = 1024 * 1024;

#[derive(Default)]
pub(crate) struct Traffic {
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
    fn json(&self) -> Value {
        let mut row = json!({
            "schema": SCHEMA, "event": "traffic", "atMs": self.at_ms,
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
    pub(crate) fn attached(&self) -> bool {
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

pub(crate) struct Tap {
    pub traffic: Arc<Traffic>,
    pub socket: PathBuf,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Tap {
    pub(crate) fn open(dir: &Path) -> io::Result<Self> {
        DirBuilder::new().mode(0o700).create(dir)?;
        let socket = dir.join("traffic.sock");
        let listener = match UnixListener::bind(&socket) {
            Ok(listener) => listener,
            Err(error) => {
                let _ = fs::remove_dir(dir);
                return Err(error);
            }
        };
        let traffic = Arc::new(Traffic::default());
        let stop = Arc::new(AtomicBool::new(false));
        let own = Arc::clone(&traffic);
        let done = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while let Ok((mut client, _)) = listener.accept() {
                if done.load(Ordering::Acquire) {
                    break;
                }
                let _ = follow(&mut client, &own, &done);
                *own.sink.lock().unwrap() = None;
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
        let _ = UnixStream::connect(&self.socket);
        if let Some(worker) = self.worker.take() {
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
    client.write_all(&bytes)
}

fn follow(client: &mut UnixStream, traffic: &Traffic, stop: &AtomicBool) -> io::Result<()> {
    client.set_write_timeout(Some(INTERVAL))?;
    client.set_read_timeout(Some(Duration::from_millis(1)))?;
    let (send, receive) = mpsc::sync_channel::<Record>(32);
    let queue = Arc::new(Queue {
        send,
        dropped: AtomicU64::new(0),
    });
    *traffic.sink.lock().unwrap() = Some(Arc::clone(&queue));
    line(client, json!({"schema": SCHEMA, "event": "ready"}))?;
    while !stop.load(Ordering::Acquire) {
        let next = receive.recv_timeout(INTERVAL);
        let dropped = queue.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            line(
                client,
                json!({"schema": SCHEMA, "event": "gap", "dropped": dropped}),
            )?;
        }
        match next {
            Ok(row) => line(client, row.json())?,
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

pub(crate) struct Stream {
    inner: TcpStream,
    traffic: Option<(Arc<Traffic>, Connection)>,
    http: bool,
}

impl Stream {
    pub(crate) fn new(inner: TcpStream, traffic: Option<Arc<Traffic>>) -> Self {
        let traffic = traffic.map(|traffic| {
            let connection = Connection {
                id: traffic.connection.fetch_add(1, Ordering::Relaxed) + 1,
                peer: inner.peer_addr().ok(),
                local: inner.local_addr().ok(),
            };
            (traffic, connection)
        });
        Self {
            inner,
            traffic,
            http: true,
        }
    }

    pub(crate) fn upgraded(&mut self) {
        self.http = false;
    }

    pub(crate) fn attached(&self) -> bool {
        self.traffic
            .as_ref()
            .is_some_and(|(traffic, _)| traffic.attached())
    }

    pub(crate) fn message(&self, direction: &'static str, message: &tungstenite::Message) {
        match message {
            tungstenite::Message::Text(text) => self.emit("websocket", direction, text.as_bytes()),
            tungstenite::Message::Binary(bytes) => self.emit("websocket.binary", direction, bytes),
            _ => {}
        }
    }

    fn emit(&self, protocol: &'static str, direction: &'static str, bytes: &[u8]) {
        if let Some((traffic, connection)) = &self.traffic {
            traffic.emit(*connection, protocol, direction, bytes);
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
            self.emit("http", "request", &buf[..n]);
        }
        Ok(n)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        if self.http && n != 0 {
            self.emit("http", "response", &buf[..n]);
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
