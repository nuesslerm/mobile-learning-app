"""Driver-neutral interaction errors and selectors."""

from typing import Any

class DriverError(RuntimeError):
    def __init__(self, verb: str, message: str, evidence: object = None) -> None:
        super().__init__(f"{verb}: {message}")
        self.verb = verb
        self.evidence = evidence


class HarnessTimeout(DriverError):
    pass



def visible_labels(observation: dict[str, Any] | list[dict[str, Any]]) -> set[str | None]:
    if isinstance(observation, list):
        return {row.get("AXLabel") or row.get("AXValue") for row in observation
                if row.get("visible") and row.get("enabled")}
    if "dom" in observation:
        labels = visible_labels({"elements": observation["dom"]})
        labels.update(row.get("name") for row in observation["accessibility"])
        return labels
    return {row.get(field) for row in observation.get("elements", []) for field in ("label", "text")}


def literal_selector(label: str) -> str:
    special = frozenset(r"\.^$*+?{}[]|()")
    return "^" + "".join(("\\" if char in special else "") + char for char in label) + "$"


def fixture_composer(observation: dict[str, Any] | list[dict[str, Any]], anchor: str) -> dict[str, float] | None:
    if not isinstance(observation, list) or anchor not in visible_labels(observation):
        return None
    fields = [row["frame"] for row in observation
              if row.get("type") == "XCUIElementTypeTextView" and row.get("visible") and row.get("enabled")
              and not any(row.get(key) for key in ("AXLabel", "AXValue", "AXUniqueId"))
              and row.get("frame", {}).get("width", 0) > 0 and row["frame"].get("height", 0) > 0]
    return fields[0] if len(fields) == 1 else None


def selector(value: object) -> tuple[str, str]:
    if not isinstance(value, dict) or len(value) != 1:
        raise ValueError("A selector needs one id or text pattern")
    strategy, pattern = next(iter(value.items()))
    if strategy not in ("id", "text") or not isinstance(pattern, str) or not pattern:
        raise ValueError("A selector needs one id or text pattern")
    return strategy, pattern
