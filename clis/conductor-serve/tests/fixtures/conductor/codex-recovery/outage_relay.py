"""Drop one disposable socket and hold its replacement until the outage item is emitted."""
from contextlib import contextmanager
import json
import select
import socket
import socketserver
from threading import Event, Lock, Thread
from time import monotonic

from reconnect_turn import CONTROL, FIRST, await_marker


class OutageRelay(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def __init__(self, port, proof, provider):
        super().__init__(("127.0.0.1", 0), Bridge)
        self.upstream = ("127.0.0.1", port)
        self.proof = proof
        self.provider = provider
        self.cut = Event()
        self.stopping = Event()
        self.lock = Lock()
        self.sequence = 0

    def opened(self):
        with self.lock:
            self.sequence += 1
            return self.sequence

    def mark(self, connection, event):
        with self.lock, self.proof.open("a") as sink:
            sink.write(json.dumps({"connection": connection, "event": event}) + "\n")

    def crossed(self, connection, marker, event):
        self.mark(connection, event)
        if self.provider is not None:
            (self.provider / marker).touch()


class Bridge(socketserver.BaseRequestHandler):
    def handle(self):
        relay = self.server
        connection = relay.opened()
        replacement = relay.cut.is_set()
        if replacement and relay.provider is not None:
            await_marker(relay.provider, CONTROL[1])
        try:
            with socket.create_connection(relay.upstream, timeout=3) as upstream:
                dropped = self.pipe(upstream, relay, connection, replacement)
            if dropped:
                relay.crossed(connection, CONTROL[0], "dropped")
        except (BrokenPipeError, ConnectionResetError):
            return

    def pipe(self, upstream, relay, connection, replacement):
        peers = {self.request: upstream, upstream: self.request}
        response = b""
        upgraded = False
        deadline = None
        while not relay.stopping.is_set():
            if deadline is not None and monotonic() >= deadline:
                relay.cut.set()
                self.request.shutdown(socket.SHUT_RDWR)
                return True
            for source in select.select(list(peers), [], [], .05)[0]:
                data = source.recv(65536)
                if not data:
                    return False
                peers[source].sendall(data)
                if source is not upstream:
                    continue
                response = response[-512:] + data
                if not upgraded and response.startswith(b"HTTP/1.1 101 "):
                    upgraded = True
                    relay.mark(connection, "upgraded")
                    if replacement:
                        relay.crossed(connection, CONTROL[2], "reconnected")
                if upgraded and not replacement and deadline is None and FIRST.encode() in response:
                    deadline = monotonic() + 0.4
        return False


@contextmanager
def outage_connection(port, proof, provider=None):
    with OutageRelay(port, proof, provider) as relay:
        worker = Thread(target=relay.serve_forever)
        worker.start()
        try:
            yield relay.server_address[1]
        finally:
            relay.stopping.set()
            relay.shutdown()
            worker.join(timeout=3)
