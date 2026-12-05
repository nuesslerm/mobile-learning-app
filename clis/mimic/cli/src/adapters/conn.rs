//! The one place a proxy of `wf mimic` opens a connection of its own, so a run can say how many it opened. A replay opens none.
use std::net::{IpAddr, SocketAddr, TcpStream};
use socket2::{Domain, Socket, Type};
use std::sync::atomic::{AtomicU64, Ordering};

static DIALS: AtomicU64 = AtomicU64::new(0);

pub fn dial(addr: SocketAddr) -> std::io::Result<TcpStream> {
    dial_from(addr, None)
}

pub fn dial_from(addr: SocketAddr, source: Option<IpAddr>) -> std::io::Result<TcpStream> {
    DIALS.fetch_add(1, Ordering::SeqCst);
    let Some(source) = source else { return TcpStream::connect(addr) };
    let socket = Socket::new(Domain::for_address(addr), Type::STREAM, None)?;
    socket.bind(&SocketAddr::new(source, 0).into())?;
    socket.connect(&addr.into())?;
    Ok(socket.into())
}

/// How many connections this process has tried to open to a server.
pub fn dials() -> u64 {
    DIALS.load(Ordering::SeqCst)
}
