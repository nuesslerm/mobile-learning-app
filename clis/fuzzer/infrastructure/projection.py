"""Read the current allowlisted state from fixture evidence."""

from pathlib import Path
from typing import Any

from .validators import Cursor


class Projection:
    def __init__(self, spec: dict[str, Any] | None) -> None:
        self.spec = spec
        if spec is not None and (
            not isinstance(spec, dict) or set(spec) != {"path", "runId", "projection", "fields"}
            or not all(isinstance(spec[key], str) and spec[key] for key in ("path", "runId", "projection"))
            or not isinstance(spec["fields"], list) or not spec["fields"]
            or not all(isinstance(key, str) and key for key in spec["fields"])
        ):
            raise ValueError("A state projection requires path, runId, projection and allowlisted fields")

    def mark(self) -> None:
        if self.spec:
            self.cursor = Cursor.mark(Path(self.spec["path"]))

    def read(self) -> dict[str, Any]:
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
