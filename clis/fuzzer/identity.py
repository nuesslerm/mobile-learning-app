"""Canonical screen identity for comparing fixture journeys across observations."""

import re
from pathlib import Path

from .checkpoints import stable_key
from .validators import Cursor

_VOLATILE = re.compile(
    r"\b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b"
    r"|\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})?"
    r"|\b\d{1,2}:\d{2}(?::\d{2})?\b"
    r"|\b\d+ (?:seconds?|minutes?|hours?|days?) ago\b",
    re.IGNORECASE,
)
_FIELDS = ("AXUniqueId", "AXLabel", "id", "label", "text", "role", "name", "type",
           "class", "enabled", "selected", "checked", "expanded", "depth")
_TEXT = ("AXUniqueId", "AXLabel", "id", "label", "text", "name")


def rows(observation):
    if isinstance(observation, list):
        return observation
    if "dom" in observation:
        return [*observation["dom"], *observation.get("accessibility", [])]
    return observation["elements"]


def _text(value):
    return _VOLATILE.sub("<volatile>", " ".join(value.split()))


def stable_selector(value):
    return isinstance(value, str) and bool(value.strip()) and not _VOLATILE.search(value)


def element(row):
    secure = row.get("type") == "XCUIElementTypeSecureTextField" or row.get("secure") is True
    return {
        field: _text(row[field]) if isinstance(row[field], str) else row[field]
        for field in _FIELDS if field in row and (not secure or field not in _TEXT)
    }


def identify(platform, observation, offered, landmarks, state):
    visible = [element(row) for row in rows(observation)
               if row.get("visible", True) and row.get("id") != "wf-browser-tap-indicator"]
    labels = {row.get(key) for row in visible for key in ("AXLabel", "label", "text", "name")
              if isinstance(row.get(key), str)}
    route = observation.get("route") if isinstance(observation, dict) else None
    markers = sorted(name for name, label in landmarks.items() if _text(label) in labels)
    overlays = [row for row in visible if row.get("role") in ("alert", "dialog", "alertdialog")
                or row.get("type") == "XCUIElementTypeSheet"]
    screen = {"route": _text(route) if isinstance(route, str) else None,
              "landmarks": markers, "overlays": overlays, "state": state}
    return stable_key([platform, screen, visible, sorted(offered)]), screen


def interaction_anchor(platform, observation, screen, controls):
    landmarks = [element(row) for row in rows(observation) if row.get("visible", True)
                 and (row.get("id") or row.get("AXUniqueId")) not in controls
                 and row.get("id") != "wf-browser-tap-indicator"]
    return stable_key([platform, screen, landmarks])


class Projection:
    def __init__(self, spec):
        self.spec = spec
        if spec is not None and (
            not isinstance(spec, dict) or set(spec) != {"path", "runId", "projection", "fields"}
            or not all(isinstance(spec[key], str) and spec[key] for key in ("path", "runId", "projection"))
            or not isinstance(spec["fields"], list) or not spec["fields"]
            or not all(isinstance(key, str) and key for key in spec["fields"])
        ):
            raise ValueError("A state projection requires path, runId, projection and allowlisted fields")

    def mark(self):
        if self.spec:
            self.cursor = Cursor.mark(Path(self.spec["path"]))

    def read(self):
        if not self.spec:
            return {}
        for row in reversed(self.cursor.events()):
            if (row.get("kind"), row.get("runId"), row.get("projection")) != (
                "state", self.spec["runId"], self.spec["projection"]
            ):
                continue
            after = row.get("after")
            if isinstance(after, dict):
                return {field: after[field] for field in self.spec["fields"] if field in after}
        return {}
