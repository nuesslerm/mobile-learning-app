"""Read the recorder's sanitized trace without waiting for cassette finalization."""

from collections import Counter, defaultdict
import json
from pathlib import Path


class CaptureProgress:
    def __init__(self, path):
        self.path = path
        self.offset = 0
        self.pending = {}
        self.commands = defaultdict(Counter)
        self.finished = False
        self.requests = 0
        self.replies = 0
        self.unanswered = 0
        self.unpaired_replies = 0
        self.duplicate_requests = 0
        self.transport_errors = 0

    def snapshot(self):
        with self.path.open("rb") as trace:
            trace.seek(self.offset)
            while line := trace.readline():
                if not line.endswith(b"\n"):
                    break
                self.offset = trace.tell()
                event = json.loads(line)
                envelope = event.get("envelope")
                key = (event.get("connection"), event.get("request"))
                if envelope == "conductor.invoke" and event.get("direction") == "c2s":
                    self.requests += 1
                    if key in self.pending:
                        self.duplicate_requests += 1
                    command = event["method"]
                    self.pending[key] = command
                    self.commands[command]["requests"] += 1
                elif envelope in ("conductor.response.ok", "conductor.response.error") and event.get("direction") == "s2c":
                    if key in self.pending:
                        command = self.pending.pop(key)
                        outcome = "success" if envelope == "conductor.response.ok" else "error"
                        self.commands[command][outcome] += 1
                        self.replies += 1
                    else:
                        self.unpaired_replies += 1
                elif event.get("kind") == "ws.close" and event.get("tcp"):
                    closed = {request for request in self.pending if request[0] == key[0]}
                    self.unanswered += len(closed)
                    for request in closed:
                        del self.pending[request]
                elif event.get("kind") == "footer":
                    self.finished = True
                elif event.get("kind") == "error":
                    self.transport_errors += 1
        return {
            "requests": self.requests,
            "replies": self.replies,
            "pending": len(self.pending),
            "unanswered": self.unanswered,
            "unpairedReplies": self.unpaired_replies,
            "duplicateRequests": self.duplicate_requests,
            "transportErrors": self.transport_errors,
        }


def cassette_commands(path):
    vocabulary = Path(__file__).resolve().parents[4] / "mimic/cli/src/domain/proxy_conductor_commands.txt"
    names = set(vocabulary.read_text().splitlines())
    commands = defaultdict(Counter)
    unpaired_replies = 0
    with path.open() as cassette:
        for line in cassette:
            interaction = json.loads(line)
            if interaction.get("op") != "ws":
                continue
            pending = {}
            for step in interaction["steps"]:
                frame = step.get("payload")
                if not isinstance(frame, dict) or type(frame.get("id")) is not int:
                    continue
                request = frame["id"]
                if step["dir"] == "c2s" and frame.get("type") == "invoke":
                    command = frame["cmd"] if frame["cmd"] in names else "<method>"
                    pending[request] = command
                    commands[command]["requests"] += 1
                elif step["dir"] == "s2c" and frame.get("type") == "response" and type(frame.get("ok")) is bool:
                    command = pending.pop(request, None)
                    if command is None:
                        unpaired_replies += 1
                    else:
                        outcome = "success" if frame.get("ok") is True else "error"
                        commands[command][outcome] += 1
    return commands, unpaired_replies


def reconcile(trace, cassette):
    progress = CaptureProgress(trace)
    live = progress.snapshot()
    saved, unpaired = cassette_commands(cassette)
    differences = [
        {"command": name, "live": dict(progress.commands.get(name, {})), "cassette": dict(saved.get(name, {}))}
        for name in sorted(progress.commands.keys() | saved.keys())
        if progress.commands.get(name) != saved.get(name)
    ]
    return {
        "ok": (progress.finished and not differences and not live["pending"] and
               not live["duplicateRequests"] and not live["transportErrors"] and live["unpairedReplies"] == unpaired),
        "traceFinished": progress.finished,
        "live": live,
        "cassette": {
            "requests": sum(count["requests"] for count in saved.values()),
            "replies": sum(count["success"] + count["error"] for count in saved.values()),
            "unpairedReplies": unpaired,
        },
        "differences": differences,
    }
