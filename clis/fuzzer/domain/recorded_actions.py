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
    effect: Literal["route", "state", "unresolved"]
    control: RuntimeControl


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
        for action in actions:
            self.controls.setdefault(control_key(action.control), []).append(action)

    def match(self, action: RecordedAction) -> list[EvidenceMatch]:
        if action.control is None or action.source_route is None:
            return []
        candidates = [
            candidate for candidate in self.controls.get(control_key(action.control), ())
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
            if action.observed:
                if candidate in compatible or candidate.effect == "unresolved" or action.destination_route is None:
                    status = "observed"
                    if (len(compatible) == 1 and not uncertain and action.replay_verified
                            and (candidate.effect == "route" or action.source != action.destination)):
                        status = "replay-verified"
                elif not compatible and not uncertain:
                    status = "deviating"
            result.append({"candidate": candidate.id, "status": status})
        return result
