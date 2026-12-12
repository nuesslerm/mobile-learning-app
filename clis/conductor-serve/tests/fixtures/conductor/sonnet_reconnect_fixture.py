"""Cause one transport disconnect while a disposable Sonnet turn is active."""

import json
import select
import socket
import socketserver
import threading
import time
from contextlib import contextmanager


class Relay(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def __init__(self, port, proof, release):
        super().__init__(("127.0.0.1", 0), RelayConnection)
        self.upstream = ("127.0.0.1", port)
        self.proof = proof
        self.release = release
        self.lock = threading.Lock()
        self.cut = False
        self.ready = False
        self.stopping = threading.Event()
        self.serial = 0

    def mark(self, connection, event):
        with self.proof.open("a") as sink:
            sink.write(json.dumps({"connection": connection, "event": event}) + "\n")


class RelayConnection(socketserver.BaseRequestHandler):
    def handle(self):
        relay = self.server
        with relay.lock:
            relay.serial += 1
            connection = relay.serial
        sockets = [self.request]
        try:
            with socket.create_connection(relay.upstream, timeout=3) as upstream:
                sockets.append(upstream)
                deadline = None
                websocket = False
                response = b""
                while not relay.stopping.is_set():
                    if deadline is not None and time.monotonic() >= deadline:
                        with relay.lock:
                            relay.cut = True
                            relay.mark(connection, "dropped")
                        break
                    for source in select.select(sockets, [], [], 0.1)[0]:
                        data = source.recv(65536)
                        if not data:
                            return
                        (upstream if source is self.request else self.request).sendall(data)
                        if source is not upstream:
                            continue
                        response = response[-512:] + data
                        if not websocket and response.startswith(b"HTTP/1.1 101 "):
                            websocket = True
                            with relay.lock:
                                relay.mark(connection, "upgraded")
                                if relay.cut and not relay.ready:
                                    relay.ready = True
                                    relay.mark(connection, "reconnected")
                                    relay.release.touch()
                        if websocket and not relay.cut and deadline is None and b"Fixture partial response." in response:
                            deadline = time.monotonic() + 1.0
        except (BrokenPipeError, ConnectionResetError):
            return


@contextmanager
def relay_connection(port, proof, release):
    with Relay(port, proof, release) as relay:
        serve = threading.Thread(target=relay.serve_forever)
        serve.start()
        try:
            yield relay.server_address[1]
        finally:
            relay.stopping.set()
            relay.shutdown()
            serve.join(timeout=3)


PROMPTS = ("Prime this fixture conversation.", "Start held turn.", "Confirm the reconnected chat.")
RESPONSES = (
    "Fixture Claude is ready.",
    "Fixture partial response.",
    "Fixture finished after reconnect.",
    "Fixture recovered after interruption.",
)


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def verify_provider(agent):
    events = rows(agent / "claude-queue.jsonl")
    if ([event["outcome"] for event in events] != ["primed", "held", "reconnect-completed", "completed"]
            or [event["prompt"].splitlines()[-1] for event in events if event["prompt"]] != list(PROMPTS)
            or len({event["session"] for event in events}) != 1):
        raise ValueError("Sonnet reconnect changed the conversation or delivered an unexpected turn")


def verify_relay(proof):
    events = rows(proof)
    if [event["event"] for event in events] != ["upgraded", "dropped", "upgraded", "reconnected"]:
        raise ValueError("Expected exactly one transport drop and replacement")
    first, dropped, replacement, reconnected = [event["connection"] for event in events]
    if first != dropped or replacement != reconnected or first == replacement:
        raise ValueError("The replacement socket did not follow the dropped connection")


def verify_wire(cassette, active, *, reopened=False):
    queries, replies = [], []
    for interaction in rows(cassette / "interactions.jsonl"):
        socket_id = interaction["id"]
        for step in interaction["steps"]:
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc["method"] in ("steer", "cancel"):
                    raise ValueError("Transport reconnect mutated the active turn")
                if rpc["method"] == "query":
                    params = rpc["params"]
                    queries.append((socket_id, params["id"], params["options"]["turnId"], params["prompt"]))
            elif step["dir"] == "s2c" and payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                params = rpc.get("params", {})
                event = params.get("event", {})
                message = event.get("rawPayload", {}).get("message", {})
                for block in message.get("content", []):
                    if block.get("text") in RESPONSES:
                        replies.append((socket_id, params["id"], event["turnId"], block["text"]))
    if reopened:
        if queries:
            raise ValueError("Reopening the recovered transcript dispatched another turn")
        return
    if tuple(query[3] for query in queries) != PROMPTS:
        raise ValueError("Expected exactly one native query for each submitted prompt")
    if {entry[1] for entry in queries + replies} != {active}:
        raise ValueError("Reconnect moved the exchange to a different chat")
    prime, held, confirmation = [entry[2] for entry in queries]
    old_socket, _, replacement = [entry[0] for entry in queries]
    if (len({prime, held, confirmation}) != len(PROMPTS) or old_socket == replacement
            or queries[1][0] != old_socket):
        raise ValueError("The held turn did not straddle two connections")
    expected = [
        (old_socket, active, prime, RESPONSES[0]),
        (old_socket, active, held, RESPONSES[1]),
        (replacement, active, held, RESPONSES[2]),
        (replacement, active, confirmation, RESPONSES[3]),
    ]
    if replies != expected:
        raise ValueError("The completion did not arrive once on the replacement socket in the original turn")
