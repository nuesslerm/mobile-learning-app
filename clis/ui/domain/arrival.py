"""Whether the screen on the device is the one the screen list names."""

from typing import Any, NamedTuple
from urllib.parse import unquote, urlsplit

from .checkpoints import stable_key
from .identity import element, on_screen, rows

ROUTE_MARKER = "fuzzer-fixture-route"
SCENARIO_MARKER = "fuzzer-fixture-scenario"
Document = dict[str, Any]


def _shown(observation: Document | list[Document]) -> list[Document]:
    return [row for row in rows(observation) if row.get("visible", True)]


def _said(observation: Document | list[Document], marker: str) -> str | None:
    """What a fixture build says of itself; None from a build without the marker."""
    for row in rows(observation):
        if marker in (row.get("id"), row.get("AXUniqueId")):
            return row.get("label") or row.get("AXLabel")
    return None


def picture(observation: Document | list[Document]) -> str:
    """Equal for two observations that show the same elements."""
    return stable_key([element(row) for row in _shown(observation)
                       if not {ROUTE_MARKER, SCENARIO_MARKER} & {row.get("id"), row.get("AXUniqueId")}])


def standing(observation: Document | list[Document]) -> str:
    """Equal for two observations that show the same elements in the same places: what slides in is not there yet."""
    return stable_key([[element(row), row.get("bounds") or row.get("frame")] for row in _shown(observation)])


def _fits(route: str, pattern: str) -> bool:
    parts, wanted = route.split("/"), pattern.split("/")
    return len(parts) == len(wanted) and all(want.startswith("[") or part == want for part, want in zip(parts, wanted, strict=True))


def _has(observation: Document | list[Document], landmark: dict[str, str]) -> bool:
    fields = ("id", "AXUniqueId") if landmark["strategy"] == "id" else ("text", "label", "name", "AXLabel")
    return any(row.get(field) == landmark["value"] for row in on_screen(_shown(observation)) for field in fields)


class Arrival(NamedTuple):
    """Whether an observation is what a visit waits for: `reason` says why not, `told` what told it apart."""
    reason: str | None
    told: tuple[str, ...] = ()
    absent: dict[str, str] | None = None
    """The element to scroll to, when only that is missing."""


def _marked(screen: Document, tapped: bool, observation: Document | list[Document]) -> Arrival:
    """The app's own word on its route and its scenario, where the build gives it."""
    told: tuple[str, ...] = ()
    route = _said(observation, ROUTE_MARKER)
    if route is not None:
        path = urlsplit(screen["opening"]["at"]).path
        if unquote(route) != unquote(path) and not (tapped and _fits(route, screen["route"])):
            return Arrival(f"The app is on {route}, not on {path}")
        told = ("route",)
    scenario, wanted = _said(observation, SCENARIO_MARKER), screen["opening"]["scenario"]
    if scenario is not None:
        if scenario != wanted:
            return Arrival(f"The app is in the scenario {scenario}, not in {wanted}")
        told = (*told, "scenario")
    return Arrival(None, told)


def arrival(screen: Document, before: str | None, observation: Document | list[Document]) -> Arrival:
    """Whether the observation is the listed screen.

    `before` is the picture its last tap started from; a screen without landmarks has to differ from it.
    A base view is the top of its page: it is never scrolled, and has arrived once it says its route and scenario."""
    reason, told, _ = marked = _marked(screen, before is not None, observation)
    if reason:
        return marked
    if landmarks := screen["landmarks"]:
        if any(_has(observation, landmark) for landmark in landmarks):
            return Arrival(None, (*told, "landmark"))
        if screen["state"]["kind"] == "base" and told == ("route", "scenario"):
            return marked
        names = ", ".join(landmark["value"] for landmark in landmarks)
        absent = None if screen["state"]["kind"] == "base" else landmarks[0]
        return Arrival(f"None of its elements is on the screen: {names}", absent=absent)
    if before is not None:
        return Arrival("Its actions changed nothing on the screen") if picture(observation) == before else Arrival(None, (*told, "change"))
    if not told or (screen["state"]["kind"] != "base" and told == ("route",)):
        return Arrival("Nothing on the screen tells this state apart")
    return marked
