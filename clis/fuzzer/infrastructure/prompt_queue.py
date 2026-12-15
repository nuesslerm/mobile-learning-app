"""Queue and steer fixture goals without releasing the active driver session."""

import json
import os
from queue import Queue
import re
import socket
from socketserver import StreamRequestHandler, UnixStreamServer
from threading import Lock, Thread
from time import monotonic_ns, time_ns
from uuid import uuid4

from ..infrastructure.command_trace import CommandTrace
from ..domain.interaction import DriverError, fixture_composer, literal_selector, visible_labels
from ..infrastructure.paths import PathStore
from ..infrastructure.tracing import GoalTrace, performance_endpoint


_LIMIT = 8192
_MUTATING_CONTROL = re.compile(
    r"\b(add|archive|clear|confirm|create|delete|dictate|dismiss all|edit|execute|install|merge|microphone|new|"
    r"pair|publish|purge|remove|rename|replace|reset|restore|revert|run|send|share|sign out|stop|submit|trust|unlink)\b",
    re.IGNORECASE,
)
_IOS_CONTROLS = {"XCUIElementTypeButton", "XCUIElementTypeLink", "XCUIElementTypeMenuItem", "XCUIElementTypeTab"}
_COMMAND_CUE = re.compile(r"\b(command|discover|find|invoke[sd]?|locate|rpc|websocket)\b", re.IGNORECASE)
_COMMAND_NAME = re.compile(r"(?<![\w.])[A-Za-z][A-Za-z0-9]*(?:[_.][A-Za-z][A-Za-z0-9]*)+(?!\w|\.[A-Za-z])")
_COMPOSE = "Enter the supplied fixture text"
_DISMISS = "Dismiss presented sheet"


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
            if op != "add" or not {"op", "goal"} <= message.keys() <= {"op", "goal", "expectText", "expectCommand", "compose"}:
                raise ValueError("Use add, steer an active goal, or stop")
            goal = _text(message["goal"], "Goal")
            expected = _text(message["expectText"], "Expected text") if "expectText" in message else None
            command = _text(message["expectCommand"], "Expected command") if "expectCommand" in message else None
            if command and (not self.trace or command == "<method>"):
                raise ValueError("A named command requires a live Mimic command trace")
            compose = None
            if "compose" in message:
                data = message["compose"]
                if not isinstance(data, dict) or set(data) != {"anchor", "text"}:
                    raise ValueError("Fixture text needs an exact anchor and text")
                anchor = _text(data["anchor"], "Fixture anchor")
                _text(data["text"], "Fixture text")
                compose = anchor, data["text"]
            job = uuid4().hex
            self.pending.put((job, goal, expected, command, compose))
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


def _fixture_controls(observation, labels, anchors, ios_app_tree, approved):
    if not isinstance(observation, list):
        return (), None
    in_app = ios_app_tree and any(row.get("type") == "XCUIElementTypeApplication"
                                 and row.get("AXLabel") == ios_app_tree for row in observation)
    if not in_app and not any(anchor in labels for anchor in anchors):
        return (), None
    controls = []
    tree = []
    workspace_entries = {label for label in approved if label.startswith("Open workspace ")}
    for row in observation:
        secure = row.get("type") == "XCUIElementTypeSecureTextField"
        tree.append({key: (None if secure and key in ("AXLabel", "AXValue", "AXUniqueId") else value)
                     for key, value in row.items()})
        label = row.get("AXLabel")
        if (row.get("visible") and row.get("enabled") and row.get("type") in _IOS_CONTROLS
                and isinstance(label, str) and label.strip() and not _MUTATING_CONTROL.search(label)
                and (not label.startswith("Open workspace ") or not workspace_entries or label in workspace_entries)):
            controls.append(label)
    return tuple(controls), tree


def _work(driver, choose, approved, max_actions, jobs, job, emit, *, min_actions=0, fixture_anchors=(),
          ios_app_tree=None, describe_screen=None, trace_run=None):
    _, goal, expected, command, compose = job
    trace = CommandTrace(jobs.trace, [command] if command else []) if jobs.trace else None
    previous = []
    seen = set()
    autonomous = not expected and not command
    trace_run = trace_run or GoalTrace(None, None)
    requested_commands = tuple(dict.fromkeys(_COMMAND_NAME.findall(goal))) if autonomous and _COMMAND_CUE.search(goal) else ()
    visible, receipts, network = (), {}, {}
    for step in range(max_actions + 1):
        try:
            observation = trace_run.call("accessibility", driver.observe_for_path)
            labels = visible_labels(observation)
            network = trace_run.call("mimic", lambda: trace.snapshot(include_other=True)) if trace else {}
            receipts = network.pop("matches", {})
        except (DriverError, OSError, ValueError) as error:
            return _unmet("observation-error", previous, visible, receipts, network, error=error)
        if not autonomous and not compose and (not expected or expected in labels) and (not command or command in receipts):
            return {"outcome": "passed", "actions": step, "observedCommands": sorted(receipts), "mimic": network}
        discovered, tree = _fixture_controls(observation, labels, fixture_anchors, ios_app_tree, approved)
        visible = tuple(dict.fromkeys([*(label for label in approved if label in labels), *discovered]))
        choices = [label for label in visible if label != "Sheet Grabber" and step < max_actions and (visible, label) not in seen]
        if compose and step < max_actions and fixture_composer(observation, compose[0]):
            choices.append(_COMPOSE)
        if (tree is not None and "Sheet Grabber" in visible and getattr(driver, "dismiss_sheet", None)
                and step < max_actions and (visible, _DISMISS) not in seen):
            choices.append(_DISMISS)
        context = {"steering": jobs.recent_notes(), "recentActions": previous[-5:],
                   "observedCommands": sorted(receipts)[-20:], "expectedText": expected,
                   "expectedCommand": command, "mimic": network}
        if requested_commands:
            context["requestedCommands"] = requested_commands
        if tree is not None:
            context["accessibilityTree"] = tree
        exhausted = "action-limit" if step == max_actions else "no-eligible-controls"
        try:
            if autonomous and (choices or visible or receipts):
                selected, evidence = trace_run.call("model", lambda: _choose_goal(
                    choose, goal, choices, visible, receipts, context, allow_unmet=step >= min_actions or not choices))
                if evidence:
                    return {"outcome": "passed", "actions": step, "evidence": evidence,
                            "observedCommands": sorted(receipts), "mimic": network}
                if selected is None:
                    return _unmet("planner-stopped" if choices else exhausted, previous, visible, receipts, network)
            elif choices:
                selected = trace_run.call("model", lambda: choose(goal + "\nFixture context: " + json.dumps(context), choices))
            else:
                return _unmet(exhausted, previous, visible, receipts, network)
            if selected not in choices:
                raise DriverError("planner", "Exploration selected an unapproved or stale control")
        except (DriverError, OSError, ValueError) as error:
            return _unmet("planner-error", previous, visible, receipts, network, error=error)
        seen.add((visible, selected))
        selector = literal_selector(selected)
        try:
            screen = trace_run.call("screen_receipt", lambda: describe_screen(observation)) if describe_screen else {}
            if selected == _COMPOSE and compose:
                compose_method = trace_run.call("input", lambda: driver.compose_fixture(*compose))
                compose = None
                previous.append(selected)
                emit("action", control=selected, inputMethod=compose_method, observedCommands=sorted(receipts), **screen)
                continue
            if selected == _DISMISS:
                gesture = trace_run.call("gesture", lambda: driver.dismiss_sheet(observation))
                previous.append(selected)
                emit("action", control=selected, gestureMethod=gesture, observedCommands=sorted(receipts), **screen)
                continue
            tap_observed = getattr(driver, "tap_observed", None)
            if tap_observed:
                tap_method = trace_run.call("tap", lambda: tap_observed(selected, selector, observation))
            else:
                def tap():
                    driver.tap("text", selector)
                    return "selector"
                tap_method = trace_run.call("tap", tap)
        except (DriverError, OSError, ValueError) as error:
            return _unmet("driver-error", previous, visible, receipts, network, error=error, attempted=selected)
        previous.append(selected)
        emit("action", control=selected, selector={"text": selector}, tapMethod=tap_method,
             observedCommands=sorted(receipts), **screen)


def _unmet(reason, previous, visible, receipts, network, *, error=None, attempted=None):
    result = {"outcome": "condition-unmet", "reason": reason, "actions": len(previous),
              "path": previous, "visibleControls": visible, "observedCommands": sorted(receipts), "mimic": network}
    if error is not None:
        result["error"] = str(error)
    if attempted is not None:
        result["attemptedControl"] = attempted
    return result


def _choose_goal(choose, goal, choices, visible, receipts, context, *, allow_unmet=True):
    taps = {label if label in (_COMPOSE, _DISMISS) else f"Tap {label}": (label, None) for label in choices}
    requested = context.get("requestedCommands", ())
    ready = requested if all(command in receipts for command in requested) else ()
    commands = ready if requested else context["observedCommands"]
    complete = {f"Finish with successful command {command}": (None, {"command": command, **receipts[command]})
                for command in commands}
    if not requested:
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


def serve(endpoint, events, open_driver, choose, *, approved, platform=None, command_trace=None, max_actions=10, min_actions=0,
          fixture_anchors=(), ios_app_tree=None, ready=None):
    if not (approved or fixture_anchors or ios_app_tree) or not 1 <= max_actions <= 30 or not 0 <= min_actions <= max_actions:
        raise ValueError("Queue runner requires a control or discovery scope and an action range within 0–30")
    jobs = _Jobs(command_trace)
    approved = tuple(dict.fromkeys(approved))
    endpoint_url = performance_endpoint()
    screens = PathStore(events.with_name(f"{events.name}.screens"))

    def describe_screen(observation):
        digest = screens.observe(platform, observation)
        name = None
        if isinstance(observation, list) and platform == "ios":
            name = next((row.get("AXLabel") or row.get("AXUniqueId") for row in observation
                         if row.get("visible") and row.get("type") == "XCUIElementTypeNavigationBar"
                         and (row.get("AXLabel") or row.get("AXUniqueId"))), None)
        return {"screen": name or digest, "observation": digest,
                "screenTree": f"{screens.directory.name}/observations/{digest}.json"}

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
                    tracer = GoalTrace(endpoint_url, platform)
                    started = monotonic_ns()
                    with tracer.span("goal") as attributes:
                        try:
                            result = _work(driver, choose, approved, max_actions, jobs, job, emit,
                                           min_actions=min_actions, fixture_anchors=fixture_anchors, ios_app_tree=ios_app_tree,
                                           describe_screen=describe_screen if platform else None, trace_run=tracer)
                        except (DriverError, OSError, ValueError) as error:
                            result = {"outcome": "condition-unmet", "reason": "observation-error", "error": str(error)}
                        attributes["api.outcome"] = result["outcome"]
                    elapsed = (monotonic_ns() - started) / 1_000_000
                    emit("finished", **result)
                    delivery = tracer.flush({"fuzzer.duration": (elapsed, "ms"), "fuzzer.queue.actions": (result.get("actions", 0), "1")})
                    if delivery is not None:
                        emit("telemetry", **delivery)
                    jobs.set_active(None)
                    processed += 1
            finally:
                server.shutdown()
                listener.join()
                emit("stopped")
    finally:
        endpoint.unlink(missing_ok=True)
    return {"processed": processed}
