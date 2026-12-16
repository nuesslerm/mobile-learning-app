//! The driving adapter: a small blocking HTTP/1.1 server over std sockets (one thread per connection) that turns requests into
//! `Service` calls, and carries `/ws` once the core's gate lets a socket through. Framing of the socket is tungstenite's; the
//! RPC session is the core's `Connection`, polled between reads.

mod infrastructure;

use infrastructure::http;
use serve_lifecycle::traffic::{self, Stream, Tap};
use std::io;
use std::net::{SocketAddr, TcpListener, ToSocketAddrs};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use t3_core::Service;

pub struct Running {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
    tap: Option<Tap>,
}

impl Running {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn shutdown_flag(&self) -> &Arc<AtomicBool> {
        &self.stop
    }

    pub fn traffic_socket(&self) -> Option<&Path> {
        self.tap.as_ref().map(|tap| tap.socket.as_path())
    }

    /// Blocks while the server runs (until `stop` from another thread).
    pub fn wait(mut self) {
        if let Some(handle) = self.accept.take() {
            let _ = handle.join();
        }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.accept.take() {
            let _ = handle.join();
        }
    }
}

pub fn serve(bind: impl ToSocketAddrs, svc: Service) -> io::Result<Running> {
    serve_with_traffic(bind, svc, None)
}

pub fn serve_with_traffic(bind: impl ToSocketAddrs, svc: Service, traffic_dir: Option<&Path>) -> io::Result<Running> {
    let listener = TcpListener::bind(bind)?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let tap = traffic::open(traffic_dir, "t3-traffic/1")?;
    let traffic = tap.as_ref().map(|tap| Arc::clone(&tap.traffic));
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let accept = std::thread::spawn(move || {
        while !flag.load(Ordering::SeqCst) {
            // the stop flag is set from elsewhere and a nonblocking accept has no notification, so the library polls both
            let arrived = waits::wait_until("a connection or the stop flag", Duration::from_millis(250), || match listener.accept() {
                Ok((stream, _)) => Some(Some(stream)),
                Err(_) => flag.load(Ordering::SeqCst).then_some(None),
            });
            if let Ok(Some(stream)) = arrived {
                let stream = Stream::new(stream, traffic.clone());
                let (svc, stop) = (svc.clone(), flag.clone());
                std::thread::spawn(move || http::handle(stream, &svc, &stop));
            }
        }
    });
    Ok(Running { addr, stop, accept: Some(accept), tap })
}
