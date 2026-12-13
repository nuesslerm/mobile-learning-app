"""Canonical screen identity for comparing fixture journeys across observations."""

import re
from collections import Counter
from difflib import SequenceMatcher
from pathlib import Path

from .checkpoints import stable_key
from .validators import Cursor

_VOLATILE = re.compile(
    r"\b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b"
    r"|\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})?"
    r"|\b\d{1,2}:\d{2}(?::\d{2})?\b"
    r"|(?<=AlgorithmsSavedList-list-)\d{13}(?=-\d+$)"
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


def normalized_selector(value):
    if isinstance(value, str) and _VOLATILE.search(value):
        return _text(value)
    return None


def element(row):
    secure = row.get("type") == "XCUIElementTypeSecureTextField" or row.get("secure") is True
    return {
        field: _text(row[field]) if isinstance(row[field], str) else row[field]
        for field in _FIELDS if field in row and (not secure or field not in _TEXT)
    }


def visible_elements(source, ignore_text):
    ids = set(ignore_text.get("ids", ()))
    unlabeled_frames = set(ignore_text.get("unlabeledFrames", ()))
    visible = []
    for row in source:
        if not row.get("visible", True) or row.get("id") == "wf-browser-tap-indicator":
            continue
        frame = row.get("frame")
        if isinstance(frame, str) and frame in unlabeled_frames and not any(
            row.get(field) for field in ("id", "label", "role", "name", "type")
        ):
            continue
        fields = element(row)
        if ids and row.get("id") in ids:
            fields.pop("text", None)
        visible.append(fields)
    return visible


def identify(platform, observation, offered, landmarks, state, *, recorded=None, ignore_text=None):
    visible = visible_elements(rows(observation), ignore_text or {})
    labels = {row.get(key) for row in visible for key in ("AXLabel", "label", "text", "name")
              if isinstance(row.get(key), str)}
    route = observation.get("route") if isinstance(observation, dict) else None
    markers = sorted(name for name, label in landmarks.items() if _text(label) in labels)
    overlays = [row for row in visible if row.get("role") in ("alert", "dialog", "alertdialog")
                or row.get("type") == "XCUIElementTypeSheet"]
    screen = {"route": _text(route) if isinstance(route, str) else None,
              "landmarks": markers, "overlays": overlays, "state": state}
    controls = sorted(offered)
    fingerprint = stable_key([platform, screen, visible, controls])
    if (platform == "browser" and recorded and fingerprint not in recorded and screen["route"]
            and any(row.get("id") == "fuzzer-fixture-route" and row.get("label") == screen["route"]
                    for row in visible)):
        # Older fingerprints include the route marker in the hierarchy only.
        legacy = {**screen, "route": None}
        legacy_key = stable_key([platform, legacy, visible, controls])
        if recorded.get(legacy_key) == legacy:
            return legacy_key, legacy
    return fingerprint, screen


def browser_view_match(before, after, *, after_scroll, ignore_text=None):
    """Match a saved browser checkpoint with today's discovery output."""
    if "dom" not in before or "dom" not in after:
        return None

    def visible(view, source):
        if ignore_text:
            return visible_elements(view[source], ignore_text)
        return [element(row) for row in view[source] if row.get("visible", True)]

    accessibility = visible(before, "accessibility")
    if accessibility != visible(after, "accessibility"):
        return None
    old, new = [[tuple(row.items()) for row in visible(view, "dom")] for view in (before, after)]
    if old == new:
        return "same-hierarchy"
    if not after_scroll:
        return None
    repeated = Counter(row.get("id") for row in accessibility)
    buttons = Counter((row.get("id"), row.get("name")) for row in accessibility if row.get("role") == "button")
    button_names = Counter(name for _, name in buttons.elements())

    def mirrored(row):
        if set(row) != {"id", "label", "text"}:
            return False
        control, label, content = row["id"], row["label"], row["text"]
        if control and label and not content:
            return repeated[control] > 1 and buttons[control, label] == 1
        return (control is None and label is None and content and button_names[content] == 1
                and any(key and name == content and repeated[key] > 1 for key, name in buttons))

    changes = [op for op in SequenceMatcher(None, old, new, autojunk=False).get_opcodes() if op[0] != "equal"]
    removed = [dict(row) for _, a, b, _, _ in changes for row in old[a:b]]
    added = [dict(row) for _, _, _, a, b in changes for row in new[a:b]]
    if len(removed) <= 1 and len(added) <= 1 and removed != added and all(map(mirrored, removed + added)):
        return "scroll-edge-row"
    return None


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
