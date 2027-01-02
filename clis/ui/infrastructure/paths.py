"""Store fixture-scoped replay segments and deduplicated screen observations."""

import json
from pathlib import Path
import tempfile
from typing import Any

from ..application.ports import Document
from ..domain.checkpoints import stable_key


SCHEMA = "fuzzer-segment/1"


def normalize(platform, observation):
    if platform == "ios" and isinstance(observation, list):
        return [
            {key: row[key] for key in ("AXUniqueId", "AXLabel", "type", "role", "enabled")
             if key in row and (key not in ("AXUniqueId", "AXLabel") or row.get("type") != "XCUIElementTypeSecureTextField")}
            for row in observation if row.get("visible", True)
        ]
    def elements(rows):
        keys = ("id", "label", "text", "role", "name", "class", "frame", "html")
        if platform == "browser":
            keys += ("enabled", "selected", "checked", "expanded", "visible")
        return [{key: row[key] for key in keys if key in row} for row in rows]

    if platform == "browser" and "dom" in observation:
        return {"dom": elements(observation["dom"]), "accessibility": elements(observation["accessibility"])}
    return elements(observation["elements"])


def read_document(path: Path) -> Document:
    return json.loads(path.read_text(encoding="utf-8"))


def write_document(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False, encoding="utf-8") as file:
        temporary = Path(file.name)
        try:
            file.write(json.dumps(value, ensure_ascii=False, sort_keys=True))
            file.write("\n")
            file.close()
            temporary.replace(path)
        finally:
            temporary.unlink(missing_ok=True)


class PathStore:
    def __init__(self, directory):
        self.directory = Path(directory)

    def observe(self, platform, observation):
        record = {"platform": platform, "elements": normalize(platform, observation)}
        digest = stable_key(record)
        path = self.directory / "observations" / f"{digest}.json"
        if not path.is_file():
            write_document(path, record)
        return digest

    def _index(self, fixture, platform, start, feature):
        return self.directory / "segments" / stable_key([fixture, platform, start, feature])

    def record(self, *, fixture, platform, feature, steps, candidate=False, commands=()):
        steps = list(steps)
        if not steps:
            raise ValueError("A path segment requires at least one action")
        if any(previous["after"] != following["before"] for previous, following in zip(steps, steps[1:])):
            raise ValueError("Adjacent actions must share a screen observation")
        start = steps[0]["before"]["screen"]
        end = steps[-1]["after"]["screen"]
        segment = {"schema": SCHEMA, "fixture": fixture, "platform": platform, "feature": feature,
                   "start": start, "end": end, "steps": steps}
        if candidate:
            segment["candidate"] = True
        if commands:
            segment["commands"] = sorted(set(commands))
        digest = stable_key(segment)
        write_document(self._index(fixture, platform, start, feature) / f"{digest}.json", segment)
        if not candidate:
            for command in segment.get("commands", []):
                write_document(self._command_index(fixture, platform, start, command) / f"{digest}.json", segment)
        return digest

    def _command_index(self, fixture, platform, start, command):
        return self.directory / "commands" / stable_key([fixture, platform, start, command])

    def by_command(self, *, fixture, platform, start, command):
        return self._segments(self._command_index(fixture, platform, start, command), False)

    def candidates(self, *, fixture, platform, start, feature, include_candidates=False):
        return self._segments(self._index(fixture, platform, start, feature), include_candidates)

    def _segments(self, index, include_candidates):
        segments = []
        for path in sorted(index.glob("*.json")):
            segment = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(segment, dict) or segment.get("schema") != SCHEMA or stable_key(segment) != path.stem:
                raise ValueError(f"Invalid saved segment {path.name}")
            if include_candidates or not segment.get("candidate"):
                segments.append(segment)
        return sorted(segments, key=lambda segment: len(segment["steps"]))
