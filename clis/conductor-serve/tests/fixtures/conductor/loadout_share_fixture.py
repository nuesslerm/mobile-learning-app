"""Loopback account routes and receipts for the Conductor loadout share journey."""

import json
from urllib.parse import urlsplit


SHARE_PAGE = "/loadout/fx123"
SHARE_REQUEST = {
    "loadout": {
        "v": 1,
        "ownerName": "Fixture",
        "items": [
            {
                "agent": "codex", "agentLabel": "Codex", "modelLabel": "GPT-5.6 Sol",
                "effortLabel": "Medium", "fastMode": False, "modelId": "gpt-5.6-sol",
                "thinkingLevel": "medium", "isDefault": True,
            },
            {
                "agent": "codex", "agentLabel": "Codex", "modelLabel": "GPT-5.6 Terra",
                "effortLabel": "Medium", "fastMode": False, "modelId": "gpt-5.6-terra",
                "thinkingLevel": "medium",
            },
        ],
    },
}


class LoadoutShare:
    def __init__(self):
        self.events = []

    def post(self, request, reply):
        if request.path != "/api/loadouts":
            return False
        try:
            length = int(request.headers.get("Content-Length", "0"))
            if not request.headers.get("Conductor-Token", "").startswith("Bearer fx-") or not 0 < length < 4096:
                raise ValueError("Invalid fixture request")
            payload = json.loads(request.rfile.read(length))
        except ValueError:
            self.events.append(("invalid request", None))
            reply(400)
            return True
        first = not self.events
        self.events.append(("share", payload))
        origin = "http://127.0.0.1:1" if first else f"http://127.0.0.1:{request.server.server_port}"
        reply(200, {"url": origin + SHARE_PAGE})
        return True

    def get(self, request, reply):
        if urlsplit(request.path).path != SHARE_PAGE:
            return False
        self.events.append(("open", request.path))
        reply(200, {"fixture": "loadout share page"})
        return True

    def verify(self):
        if self.events != [("share", SHARE_REQUEST), ("share", SHARE_REQUEST), ("open", SHARE_PAGE)]:
            raise ValueError(f"Unexpected loadout share requests or opener calls: {self.events!r}")
        return {"sharePayload": SHARE_REQUEST, "rejectedLinks": 1, "openedPath": SHARE_PAGE}
