"""Read the recorder's sanitized trace without waiting for cassette finalization."""

import json


class CaptureProgress:
    def __init__(self, path):
        self.path = path
        self.offset = 0
        self.pending = set()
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
                    self.pending.add(key)
                elif envelope in ("conductor.response.ok", "conductor.response.error") and event.get("direction") == "s2c":
                    if key in self.pending:
                        self.pending.remove(key)
                        self.replies += 1
                    else:
                        self.unpaired_replies += 1
                elif event.get("kind") == "ws.close" and event.get("tcp"):
                    closed = {request for request in self.pending if request[0] == key[0]}
                    self.unanswered += len(closed)
                    self.pending.difference_update(closed)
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
