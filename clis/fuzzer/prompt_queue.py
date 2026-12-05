"""Queue and steer fixture goals without releasing the active driver session."""

import json
import os
from queue import Queue
import socket
from socketserver import StreamRequestHandler, UnixStreamServer
from threading import Lock, Thread
from time import time_ns
from uuid import uuid4

from .command_trace import CommandTrace
from .driver import DriverError, literal_selector, visible_labels


_LIMIT = 8192


def _read(stream):
    line = stream.readline(_LIMIT + 1)
    if not line.endswith(b"\n") or len(line) > _LIMIT:
        raise ValueError("Expected one JSON message of at most 8192 bytes")
    return json.loads(line)


def request(endpoint, message):
    body = (json.dumps(message) + "\n").encode()
    if len(body) > _LIMIT:
        raise ValueError("Queue message is too long")
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(4)
        client.connect(str(endpoint))
        client.sendall(body)
        with client.makefile("rb") as stream:
            response = _read(stream)
    if not response["ok"]:
        raise ValueError(response["error"])
    return response


class _Jobs:
    def __init__(self, trace):
        self.pending = Queue()
        self.lock = Lock()
        self.active = None
        self.notes = []
        self.accepting = True
        self.trace = trace

    def accept(self, message):
        if not isinstance(message, dict):
            raise ValueError("Queue requests must be JSON objects")
        op = message.get("op")
        with self.lock:
            if op == "steer" and set(message) == {"op", "note"} and self.active:
                self.notes.append(_text(message["note"], "Steering note"))
                return {"ok": True, "job": self.active}
            if not self.accepting:
                raise ValueError("Queue is draining")
            if op == "stop" and set(message) == {"op"}:
                self.accepting = False
                self.pending.put(None)
                return {"ok": True}
            if op != "add" or not {"op", "goal"} <= message.keys() <= {"op", "goal", "expectText", "expectCommand"}:
                raise ValueError("Use add, steer an active goal, or stop")
            goal = _text(message["goal"], "Goal")
            expected = _text(message["expectText"], "Expected text") if "expectText" in message else None
            command = _text(message["expectCommand"], "Expected command") if "expectCommand" in message else None
            if command and (not self.trace or command == "<method>"):
                raise ValueError("A named command requires a live Mimic command trace")
            job = uuid4().hex
            self.pending.put((job, goal, expected, command))
            return {"ok": True, "job": job}

    def set_active(self, job):
        with self.lock:
            self.active = job
            self.notes.clear()

    def recent_notes(self):
        with self.lock:
            return self.notes[-5:]


def _text(value, label):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{label} must be nonempty text")
    return value.strip()


def _work(driver, choose, approved, max_actions, jobs, job, emit, *, min_actions=0):
    _, goal, expected, command = job
    trace = CommandTrace(jobs.trace, [command] if command else []) if jobs.trace else None
    previous = []
    seen = set()
    autonomous = not expected and not command
    for step in range(max_actions + 1):
        labels = visible_labels(driver.observe_for_path())
        network = trace.snapshot(include_other=True) if trace else {}
        receipts = network.pop("matches", {})
        if not autonomous and (not expected or expected in labels) and (not command or command in receipts):
            return {"outcome": "passed", "actions": step, "observedCommands": sorted(receipts), "mimic": network}
        visible = tuple(label for label in approved if label in labels)
        choices = [label for label in visible if step < max_actions and (visible, label) not in seen]
        context = {"steering": jobs.recent_notes(), "recentActions": previous[-5:],
                   "observedCommands": sorted(receipts)[-20:], "expectedText": expected,
                   "expectedCommand": command, "mimic": network}
        if autonomous:
            selected, evidence = _choose_goal(choose, goal, choices, visible, receipts, context,
                                              allow_unmet=step >= min_actions or not choices)
            if evidence:
                return {"outcome": "passed", "actions": step, "evidence": evidence,
                        "observedCommands": sorted(receipts), "mimic": network}
            if selected is None:
                break
        else:
            if not choices:
                break
            selected = choose(goal + "\nFixture context: " + json.dumps(context), choices)
        if selected not in choices:
            raise DriverError("planner", "Exploration selected an unapproved or stale control")
        seen.add((visible, selected))
        driver.tap("text", literal_selector(selected))
        previous.append(selected)
        emit("action", control=selected, observedCommands=sorted(receipts))
    return {"outcome": "condition-unmet", "actions": len(previous), "observedCommands": sorted(receipts), "mimic": network}


def _choose_goal(choose, goal, choices, visible, receipts, context, *, allow_unmet=True):
    taps = {f"Tap {label}": (label, None) for label in choices}
    complete = {f"Finish with successful command {command}": (None, {"command": command, **receipts[command]})
                for command in context["observedCommands"]}
    complete.update({f"Finish with visible label {label}": (None, {"text": label}) for label in visible})
    options = {**taps, **complete}
    if allow_unmet:
        options["Stop with goal unmet"] = (None, None)
    prompt = ("Select the next fixture step only from the offered choices. Choose a Finish option only "
              "if its evidence satisfies the goal.\n"
              + json.dumps({"goal": goal, "progress": context}))
    decision = choose(prompt, list(options))
    if decision not in options:
        raise DriverError("planner", "Completion must cite a visible fixture label or a successful command receipt")
    return options[decision]


def serve(endpoint, events, open_driver, choose, *, approved, command_trace=None, max_actions=10, min_actions=0, ready=None):
    if not approved or not 1 <= max_actions <= 30 or not 0 <= min_actions <= max_actions:
        raise ValueError("Queue runner requires approved controls and an action range within 0–30")
    jobs = _Jobs(command_trace)
    approved = tuple(dict.fromkeys(approved))

    class Handler(StreamRequestHandler):
        def handle(self):
            self.connection.settimeout(3)
            try:
                response = jobs.accept(_read(self.rfile))
            except (OSError, ValueError) as error:
                response = {"ok": False, "error": str(error)}
            self.wfile.write((json.dumps(response) + "\n").encode())

    endpoint = endpoint.absolute()
    mode = os.umask(0o177)
    try:
        server = UnixStreamServer(str(endpoint), Handler)
    finally:
        os.umask(mode)
    processed = 0
    try:
        with server, events.open("x", encoding="utf-8") as output, open_driver() as driver:
            def emit(kind, **fields):
                print(json.dumps({"event": kind, "job": jobs.active, "at_ms": time_ns() // 1_000_000, **fields}), file=output, flush=True)

            listener = Thread(target=server.serve_forever, daemon=True)
            listener.start()
            emit("ready")
            if ready:
                ready.set()
            try:
                while (job := jobs.pending.get()) is not None:
                    jobs.set_active(job[0])
                    emit("started")
                    try:
                        result = _work(driver, choose, approved, max_actions, jobs, job, emit, min_actions=min_actions)
                    except (DriverError, OSError, ValueError) as error:
                        result = {"outcome": "condition-unmet", "error": str(error)}
                    emit("finished", **result)
                    jobs.set_active(None)
                    processed += 1
            finally:
                server.shutdown()
                listener.join()
                emit("stopped")
    finally:
        endpoint.unlink(missing_ok=True)
    return {"processed": processed}
