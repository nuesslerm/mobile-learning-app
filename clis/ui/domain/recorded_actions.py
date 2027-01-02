"""Correlate a runtime transition with the source actions that can account for it."""

from dataclasses import dataclass
from typing import Literal, TypedDict

from .action_priority import RuntimeControl, control_key, matches_route


EvidenceStatus = Literal["inferred", "observed", "replay-verified", "deviating"]


@dataclass(frozen=True)
class MappedAction:
    id: str
    source: str | None
    destination: str | None
    effect: Literal["route", "state", "external", "unresolved"]
    control: RuntimeControl
    template_suffix: str | None = None


@dataclass(frozen=True)
class RecordedAction:
    source_route: str | None
    destination_route: str | None
    source: str
    destination: str
    control: RuntimeControl | None
    observed: bool
    replay_verified: bool


class EvidenceMatch(TypedDict):
    candidate: str
    status: EvidenceStatus


class ActionIndex:
    def __init__(self, actions: list[MappedAction]) -> None:
        self.controls: dict[tuple[str, str, str], list[MappedAction]] = {}
        self.templates: dict[str, list[MappedAction]] = {}
        for action in actions:
            if action.template_suffix is None:
                self.controls.setdefault(control_key(action.control), []).append(action)
            else:
                self.templates.setdefault(action.control["verb"], []).append(action)

    def match(self, action: RecordedAction) -> list[EvidenceMatch]:
        if action.control is None or action.source_route is None:
            return []
        available = list(self.controls.get(control_key(action.control), ()))
        if action.control["strategy"] == "id":
            value = action.control["selector"]
            for candidate in self.templates.get(action.control["verb"], ()):
                prefix = candidate.control["selector"]
                suffix = candidate.template_suffix or ""
                if len(value) > len(prefix) + len(suffix) and value.startswith(prefix) and value.endswith(suffix):
                    available.append(candidate)
        candidates = [
            candidate for candidate in available
            if matches_route(candidate.source, action.source_route)
        ]
        if any(candidate.source == action.source_route for candidate in candidates):
            candidates = [candidate for candidate in candidates if candidate.source == action.source_route]
        compatible = [
            candidate for candidate in candidates if action.destination_route is not None and (
                (candidate.effect == "route" and matches_route(candidate.destination, action.destination_route))
                or (candidate.effect == "state" and action.source_route == action.destination_route)
            )
        ]
        uncertain = any(candidate.effect == "unresolved" for candidate in candidates)
        result: list[EvidenceMatch] = []
        for candidate in candidates:
            status: EvidenceStatus = "inferred"
            if action.observed and candidate.effect != "external":
                if candidate in compatible or candidate.effect == "unresolved" or action.destination_route is None:
                    status = "observed"
                    if (len(compatible) == 1 and not uncertain and action.replay_verified
                            and (candidate.template_suffix is None or candidate.destination == action.destination_route)
                            and (candidate.effect == "route" or action.source != action.destination)):
                        status = "replay-verified"
                elif not compatible and not uncertain:
                    status = "deviating"
            result.append({"candidate": candidate.id, "status": status})
        return result
