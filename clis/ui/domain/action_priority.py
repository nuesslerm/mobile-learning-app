"""Rank source-derived actions using observed costs and coverage."""

from dataclasses import dataclass
from statistics import median
from typing import TypedDict


class RuntimeControl(TypedDict):
    strategy: str
    selector: str
    verb: str


class Priority(TypedDict):
    candidate: str
    route: str | None
    control: RuntimeControl | None
    score: float
    weights: dict[str, int]
    estimatedMs: int
    observedTransitions: int


@dataclass(frozen=True)
class Candidate:
    id: str
    route: str | None
    control: RuntimeControl | None
    source: str
    resolution: str
    impact: str


@dataclass(frozen=True)
class Observation:
    route: str
    control: RuntimeControl
    duration_ms: int | None
    restore_steps: int | None


def canonical_route(route: str) -> str:
    if route == "/mla-tamagui" or route.startswith("/mla-tamagui/"):
        route = route.removeprefix("/mla-tamagui")
    return route.split("?", 1)[0].rstrip("/") or "/"


def control_key(control: RuntimeControl) -> tuple[str, str, str]:
    return control["strategy"], control["selector"], control["verb"]


def matches_route(pattern: str | None, route: str) -> bool:
    if pattern is None or pattern == route:
        return True
    expected, actual = pattern.strip("/").split("/"), route.strip("/").split("/") if route != "/" else []
    if expected[-1].startswith("[...") and expected[-1].endswith("]"):
        if len(actual) < len(expected):
            return False
        expected, actual = expected[:-1], actual[:len(expected) - 1]
    return len(expected) == len(actual) and all(
        part == value or (part.startswith("[") and part.endswith("]") and bool(value))
        for part, value in zip(expected, actual, strict=True)
    )


def prioritize(candidates: list[Candidate], observations: list[Observation], changed: set[str]) -> list[Priority]:
    by_control: dict[tuple[str, str, str], list[Observation]] = {}
    for row in observations:
        by_control.setdefault(control_key(row.control), []).append(row)
    result: list[Priority] = []
    for case in candidates:
        observations_for_control = by_control.get(control_key(case.control), ()) if case.control else ()
        seen = [row for row in observations_for_control if matches_route(case.route, row.route)]
        durations = [row.duration_ms for row in seen if row.duration_ms is not None]
        restore = [row.restore_steps for row in seen if row.restore_steps is not None]
        estimated = max(100, round(median(durations)) if durations else 750)
        estimated += 650 * (round(median(restore)) if restore else 1)
        weights = {"userImpact": {"navigation": 5, "state": 4, "gesture": 3}.get(case.impact, 2)}
        if case.control is not None and not seen:
            weights["coverageGap"] = 4
        if case.source in changed:
            weights["changedCode"] = 4
        if case.resolution == "unresolved":
            weights["unresolvedBehavior"] = 1
        result.append({
            "candidate": case.id, "route": case.route, "control": case.control,
            "score": round(sum(weights.values()) * 1_000 / estimated, 4), "weights": weights,
            "estimatedMs": estimated, "observedTransitions": len(seen),
        })
    return sorted(result, key=lambda row: (row["control"] is None, -row["score"], row["candidate"]))


class PriorityIndex:
    def __init__(self, ranked: list[Priority]) -> None:
        self.controls: dict[tuple[str, str, str], list[Priority]] = {}
        for row in ranked:
            if row["control"] is not None:
                self.controls.setdefault(control_key(row["control"]), []).append(row)

    def score(self, route: str, action: RuntimeControl) -> float:
        canonical = canonical_route(route)
        return max((row["score"] for row in self.controls.get(control_key(action), ())
                    if matches_route(row["route"], canonical)), default=0.0)
