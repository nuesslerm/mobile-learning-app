"""Verify successful commands in a live, sanitized Mimic WebSocket trace."""

import time

from .validators import Cursor


class CommandTrace:
    def __init__(self, path, targets):
        self.cursor = Cursor.mark(path)
        self.targets = tuple(dict.fromkeys(targets))

    def matches(self):
        pending = {}
        matched = {}
        for event in self.cursor.events():
            if not isinstance(event, dict):
                raise ValueError("Mimic command traces must contain JSON objects")
            kind = event.get("kind")
            connection = event.get("connection")
            if not isinstance(connection, str) or not connection:
                continue
            if kind == "ws.close" and event.get("tcp"):
                pending = {key: value for key, value in pending.items() if key[0] != connection}
            request = event.get("request")
            if kind != "ws.frame" or not isinstance(request, str) or not request:
                continue
            envelope = event.get("envelope")
            key = (connection, request)
            if envelope == "conductor.invoke" and event.get("direction") == "c2s":
                pending[key] = event.get("method") if key not in pending else None
            elif envelope in ("conductor.response.ok", "conductor.response.error") and event.get("direction") == "s2c":
                command = pending.pop(key, None)
                if envelope == "conductor.response.ok" and command in self.targets:
                    matched[command] = {"connection": connection, "request": request}
        return matched

    def wait(self, seconds):
        deadline = time.monotonic() + seconds
        while True:
            matches = self.matches()
            remaining = deadline - time.monotonic()
            if len(matches) == len(self.targets) or remaining <= 0:
                return {"met": len(matches) == len(self.targets), "matches": matches,
                        "missing": [target for target in self.targets if target not in matches]}
            time.sleep(min(0.1, remaining))
