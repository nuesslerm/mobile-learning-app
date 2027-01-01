"""Reusable discovery checkpoints. App adapters own state and screen semantics."""

from hashlib import sha256
import json
from collections.abc import Iterable
from typing import TypedDict

SCHEMA = "electron-discovery-checkpoint/1"
LIMIT = 8
MAX_STEPS = 12


class Step(TypedDict):
    screen: str
    target: str
    nextScreen: str


class CheckpointError(ValueError):
    pass


class CheckpointDrift(CheckpointError):
    def __init__(self, step: Step, observed: str) -> None:
        self.step = step
        self.observed = observed
        self.observed_route: list[Step] | None = None
        super().__init__(f"Checkpoint expected screen {step['nextScreen']}, observed {observed}")


def params_map(params: object) -> dict[str, str]:
    if (not isinstance(params, dict) or len(params) > 16 or
        any(not isinstance(key, str) or not key or len(key) > 64
            or not isinstance(value, str) or len(value) > 1024
            for key, value in params.items())):
        raise CheckpointError("Checkpoint parameters must be a bounded string map")
    return dict(params)


def stable_key(value: object) -> str:
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def capture_route(actions: Iterable[object], *, max_steps: int = MAX_STEPS) -> list[Step]:
    route: list[Step] = []
    for action in actions:
        if not isinstance(action, dict) or action.get("stillLoading"):
            return []
        step = {key: action.get(key) for key in ("screen", "target", "nextScreen")}
        if not all(isinstance(value, str) and 0 < len(value) <= 256 for value in step.values()):
            if all(value is None for value in step.values()):
                continue
            return []
        if route and route[-1]["nextScreen"] != step["screen"]:
            return []
        route.append(Step(screen=step["screen"], target=step["target"], nextScreen=step["nextScreen"]))
    return route[:max_steps]


def remember(index, fixture, origin, route=(), *, state=None, limit=LIMIT):
    route = list(route)
    if route:
        if capture_route(route) != route:
            return None
        identity = {"screen": route[-1]["nextScreen"]}
    elif state is not None:
        identity = {"state": state}
    else:
        return None
    key = stable_key({"fixture": fixture, **identity})
    entry = {"schema": SCHEMA, "fixture": fixture, "origin": origin, "route": route}
    if state is not None:
        entry["state"] = state
    known = index.get(key)
    if known is not None and len(known["route"]) <= len(route):
        return None
    if known is None and len(index) >= limit:
        return None
    index[key] = entry
    return key


def candidates(index, fixture, used):
    eligible = [(key, entry) for key, entry in index.items()
                if key not in used and isinstance(entry, dict) and entry.get("schema") == SCHEMA
                and entry.get("fixture") == fixture and isinstance(entry.get("origin"), dict)
                and isinstance(entry.get("route"), list)]
    yield from sorted(eligible, key=lambda item: (len(item[1]["route"]), item[0]))
