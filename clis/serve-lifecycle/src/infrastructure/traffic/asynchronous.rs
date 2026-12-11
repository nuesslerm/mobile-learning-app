use super::{Observation, Traffic};
use axum::serve::Listener;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};

pub struct ObservedListener {
    listener: TcpListener,
    traffic: Option<Arc<Traffic>>,
}

impl ObservedListener {
    pub fn new(listener: TcpListener, traffic: Option<Arc<Traffic>>) -> Self {
        Self { listener, traffic }
    }
}

impl Listener for ObservedListener {
    type Io = ObservedStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (stream, peer) = Listener::accept(&mut self.listener).await;
        let observe = self
            .traffic
            .clone()
            .map(|traffic| Observation::new(traffic, Some(peer), stream.local_addr().ok()));
        (ObservedStream { stream, observe }, peer)
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}

pub struct ObservedStream {
    stream: TcpStream,
    observe: Option<Observation>,
}

impl AsyncRead for ObservedStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = Pin::new(&mut self.stream).poll_read(cx, buf);
        if let (Poll::Ready(Ok(())), Some(tap)) = (&result, &self.observe) {
            let bytes = &buf.filled()[before..];
            if !bytes.is_empty() {
                tap.emit("tcp", "request", bytes);
            }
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
        if let (Poll::Ready(Ok(n)), Some(tap)) = (&result, &self.observe) {
            if *n != 0 {
                tap.emit("tcp", "response", &buf[..*n]);
            }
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
        if let (Poll::Ready(Ok(written)), Some(tap)) = (&result, &self.observe) {
            let mut remaining = *written;
            for buffer in buffers {
                let written = remaining.min(buffer.len());
                if written != 0 {
                    tap.emit("tcp", "response", &buffer[..written]);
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
