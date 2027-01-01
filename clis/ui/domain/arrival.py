"""Whether the screen on the device is the one the screen list names."""

from typing import Any

from .checkpoints import stable_key
from .identity import element, rows

ROUTE_MARKER = "fuzzer-fixture-route"
Document = dict[str, Any]


def _shown(observation: Document | list[Document]) -> list[Document]:
    return [row for row in rows(observation) if row.get("visible", True)]


def route_of(observation: Document | list[Document]) -> str | None:
    """The route the app says it is on, when the build carries the marker."""
    for row in rows(observation):
        if ROUTE_MARKER in (row.get("id"), row.get("AXUniqueId")):
            return row.get("label") or row.get("AXLabel")
    return None


def picture(observation: Document | list[Document]) -> str:
    """Equal for two observations that show the same elements."""
    return stable_key([element(row) for row in _shown(observation) if ROUTE_MARKER not in (row.get("id"), row.get("AXUniqueId"))])


def _has(observation: Document | list[Document], landmark: dict[str, str]) -> bool:
    fields = ("id", "AXUniqueId") if landmark["strategy"] == "id" else ("text", "label", "name", "AXLabel")
    return any(row.get(field) == landmark["value"] for row in _shown(observation) for field in fields)


def missing(screen: Document, path: str, before: str | None, observation: Document | list[Document]) -> tuple[str | None, list[str]]:
    """Why the observation is not the listed screen, or None and what told it apart.

    `before` is the picture the actions started from; a screen without landmarks has to differ from it."""
    told: list[str] = []
    route = route_of(observation)
    if route is not None:
        if route != path:
            return f"The app is on {route}, not on {path}", told
        told.append("route")
    if screen["landmarks"]:
        if not any(_has(observation, landmark) for landmark in screen["landmarks"]):
            names = ", ".join(landmark["value"] for landmark in screen["landmarks"])
            return f"None of its elements is on the screen: {names}", told
        told.append("landmark")
    elif before is not None:
        if picture(observation) == before:
            return "Its actions changed nothing on the screen", told
        told.append("change")
    if not told or (screen["state"]["kind"] != "base" and told == ["route"]):
        return "Nothing on the screen tells this state apart", told
    return None, told
