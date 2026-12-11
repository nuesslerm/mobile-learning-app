use axum::serve::Listener;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io;
use std::net::SocketAddr;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream, UnixListener, UnixStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

const SCHEMA: &str = "rca-service-traffic/1";
const MAX_CHUNK: usize = 1024 * 1024;

#[derive(Default)]
struct Traffic {
    sink: Mutex<Option<Arc<Queue>>>,
    connection: AtomicU64,
}

struct Queue {
    rows: mpsc::Sender<Row>,
    dropped: AtomicU64,
}

struct Row {
    at_ms: u64,
    connection: u64,
    peer: SocketAddr,
    local: Option<SocketAddr>,
    direction: &'static str,
    bytes: Vec<u8>,
    part: usize,
    last: bool,
}

impl Row {
    fn json(&self) -> Value {
        let mut row = json!({
            "schema": SCHEMA, "event": "traffic", "atMs": self.at_ms,
            "connection": self.connection, "peer": self.peer, "local": self.local,
            "protocol": "tcp", "direction": self.direction,
            "part": self.part, "last": self.last, "bytes": self.bytes.len()
        });
        match std::str::from_utf8(&self.bytes) {
            Ok(text) => row["text"] = json!(text),
            Err(_) => row["base64"] = json!(STANDARD.encode(&self.bytes)),
        }
        row
    }
}

pub struct Tap {
    socket: PathBuf,
    task: JoinHandle<()>,
    traffic: Arc<Traffic>,
}

impl Tap {
    pub fn open(dir: &Path) -> io::Result<Self> {
        std::fs::DirBuilder::new().mode(0o700).create(dir)?;
        let socket = dir.join("traffic.sock");
        let listener = match UnixListener::bind(&socket) {
            Ok(listener) => listener,
            Err(error) => {
                let _ = std::fs::remove_dir(dir);
                return Err(error);
            }
        };
        let traffic = Arc::new(Traffic::default());
        let observer = traffic.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut client, _)) = listener.accept().await {
                let (send, receive) = mpsc::channel(32);
                let queue = Arc::new(Queue {
                    rows: send,
                    dropped: AtomicU64::new(0),
                });
                *observer.sink.lock().unwrap() = Some(queue.clone());
                let _ = follow(&mut client, receive, &queue.dropped).await;
                *observer.sink.lock().unwrap() = None;
            }
        });
        Ok(Self {
            socket,
            task,
            traffic,
        })
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.task.abort();
        let _ = std::fs::remove_file(&self.socket);
        if let Some(dir) = self.socket.parent() {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

async fn line(client: &mut UnixStream, row: Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(&row)?;
    bytes.push(b'\n');
    tokio::time::timeout(Duration::from_millis(100), client.write_all(&bytes)).await?
}

async fn follow(
    client: &mut UnixStream,
    mut rows: mpsc::Receiver<Row>,
    dropped: &AtomicU64,
) -> io::Result<()> {
    line(client, json!({"schema": SCHEMA, "event": "ready"})).await?;
    let mut input = [0];
    loop {
        tokio::select! {
            read = client.read(&mut input) => return read.map(|_| ()),
            row = rows.recv() => {
                let Some(row) = row else { return Ok(()) };
                let dropped = dropped.swap(0, Ordering::Relaxed);
                if dropped > 0 {
                    line(client, json!({"schema": SCHEMA, "event": "gap", "dropped": dropped})).await?;
                }
                line(client, row.json()).await?;
            }
        }
    }
}

pub struct ObservedListener {
    listener: TcpListener,
    traffic: Option<Arc<Traffic>>,
}

impl ObservedListener {
    pub fn new(listener: TcpListener, tap: Option<&Tap>) -> Self {
        Self {
            listener,
            traffic: tap.map(|tap| tap.traffic.clone()),
        }
    }
}

impl Listener for ObservedListener {
    type Io = ObservedStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (stream, peer) = Listener::accept(&mut self.listener).await;
        let _ = stream.set_nodelay(true);
        let observation = self.traffic.clone().map(|traffic| Observation {
            connection: traffic.connection.fetch_add(1, Ordering::Relaxed) + 1,
            local: stream.local_addr().ok(),
            peer,
            traffic,
        });
        (
            ObservedStream {
                stream,
                observation,
            },
            peer,
        )
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}

struct Observation {
    traffic: Arc<Traffic>,
    connection: u64,
    peer: SocketAddr,
    local: Option<SocketAddr>,
}

impl Observation {
    fn emit(&self, direction: &'static str, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let Some(sink) = self.traffic.sink.lock().unwrap().clone() else {
            return;
        };
        let at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let total = bytes.len().div_ceil(MAX_CHUNK);
        for (part, bytes) in bytes.chunks(MAX_CHUNK).enumerate() {
            let row = Row {
                at_ms,
                connection: self.connection,
                peer: self.peer,
                local: self.local,
                direction,
                bytes: bytes.to_vec(),
                part,
                last: part + 1 == total,
            };
            if sink.rows.try_send(row).is_err() {
                sink.dropped
                    .fetch_add((total - part) as u64, Ordering::Relaxed);
                break;
            }
        }
    }
}

pub struct ObservedStream {
    stream: TcpStream,
    observation: Option<Observation>,
}

impl AsyncRead for ObservedStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = Pin::new(&mut self.stream).poll_read(cx, buf);
        if let (Poll::Ready(Ok(())), Some(tap)) = (&result, &self.observation) {
            tap.emit("request", &buf.filled()[before..]);
        }
        result
    }
}

impl AsyncWrite for ObservedStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.stream).poll_write(cx, buf);
        if let (Poll::Ready(Ok(n)), Some(tap)) = (&result, &self.observation) {
            tap.emit("response", &buf[..*n]);
        }
        result
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.stream).poll_write_vectored(cx, buffers);
        if let (Poll::Ready(Ok(written)), Some(tap)) = (&result, &self.observation) {
            let mut remaining = *written;
            for buffer in buffers {
                let written = remaining.min(buffer.len());
                if written != 0 {
                    tap.emit("response", &buffer[..written]);
                    remaining -= written;
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::ConnectInfo;
    use axum::routing::get;
    use axum::serve::ListenerExt;
    use axum::Router;
    use std::os::unix::fs::PermissionsExt;
    use tokio::io::{AsyncBufReadExt, BufReader};

    #[tokio::test]
    async fn given_an_attached_monitor_when_http_is_served_then_exact_bytes_and_peer_are_kept() {
        tokio::time::timeout(Duration::from_secs(5), async {
            // Given a private local monitor and a server that uses peer identity
            let root = tempfile::tempdir_in("/tmp").unwrap();
            let dir = root.path().join("monitor");
            let tap = Tap::open(&dir).unwrap();
            assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o777, 0o700);
            let mut reader =
                BufReader::new(UnixStream::connect(tap.socket()).await.unwrap()).lines();
            let ready: Value =
                serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(ready["event"], "ready");
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let listener = ObservedListener::new(listener, Some(&tap)).tap_io(|_| {});
            let router = Router::new().route(
                "/",
                get(|ConnectInfo(peer): ConnectInfo<SocketAddr>| async move { peer.to_string() }),
            );
            let server = tokio::spawn(async move {
                axum::serve(
                    listener,
                    router.into_make_service_with_connect_info::<SocketAddr>(),
                )
                .await
                .unwrap();
            });

            // When the client issues a request
            let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
            let mut client = TcpStream::connect(address).await.unwrap();
            let peer = client.local_addr().unwrap().to_string();
            client.write_all(request).await.unwrap();
            let mut response = Vec::new();
            client.read_to_end(&mut response).await.unwrap();
            assert!(response.ends_with(peer.as_bytes()));

            // Then both wire streams reconstruct exactly and share one connection id
            let mut received = Vec::new();
            let mut sent = Vec::new();
            while sent.len() < response.len() {
                let row: Value =
                    serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
                assert_eq!(row["schema"], SCHEMA);
                assert_eq!(row["connection"], 1);
                assert_eq!(row["peer"], peer);
                let bytes = row["text"].as_str().unwrap().as_bytes();
                match row["direction"].as_str().unwrap() {
                    "request" => received.extend_from_slice(bytes),
                    "response" => sent.extend_from_slice(bytes),
                    direction => panic!("unexpected direction {direction}"),
                }
            }
            assert_eq!(received, request);
            assert_eq!(sent, response);
            server.abort();
            drop(tap);
            assert!(!dir.exists());
        })
        .await
        .unwrap();
    }
}
