"""Reusable discovery checkpoints. App adapters own state and screen semantics."""

from hashlib import sha256
import json
import time

SCHEMA = "electron-discovery-checkpoint/1"
LIMIT = 8
MAX_STEPS = 12


class CheckpointError(ValueError):
    pass


class CheckpointDrift(CheckpointError):
    def __init__(self, step, observed):
        self.step = step
        self.observed = observed
        self.observed_route = None
        super().__init__(f"Checkpoint expected screen {step['nextScreen']}, observed {observed}")


def params_map(params):
    if (not isinstance(params, dict) or len(params) > 16 or
        any(not isinstance(key, str) or not key or len(key) > 64
            or not isinstance(value, str) or len(value) > 1024
            for key, value in params.items())):
        raise CheckpointError("Checkpoint parameters must be a bounded string map")
    return dict(params)


def save_state(adapter, context):
    params = adapter.save(context)
    if params is None:
        return None
    return {"adapter": adapter.name, "params": params_map(params)}


def restore_state(adapter, context, state):
    if not isinstance(state, dict) or set(state) != {"adapter", "params"} or state["adapter"] != adapter.name:
        raise CheckpointError("Checkpoint belongs to another state adapter")
    adapter.restore(context, params_map(state["params"]))


def stable_key(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def capture_route(actions, *, max_steps=MAX_STEPS):
    route = []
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
        route.append(step)
    return route[:max_steps]


def restore_route(route, read, tap, escape, *, wait_seconds=5, max_steps=MAX_STEPS,
                  equivalent=None, required_action=None, settled_alternate=None, reader_after=None):
    """Resolve each recorded control by name against the current screen."""
    if not route or len(route) > max_steps or capture_route(route, max_steps=max_steps) != route:
        raise CheckpointError("Invalid checkpoint route")

    def expected(state, previous=None, next_action=None):
        observe = reader_after(previous) if previous and reader_after else read
        deadline = time.monotonic() + wait_seconds
        last = None
        while True:
            current, controls = observe()
            if current == state:
                return current, controls
            if (previous and equivalent and (next_action is None or next_action in controls.values())
                    and equivalent(previous, current)):
                return current, controls
            if previous and settled_alternate and current == last and settled_alternate(previous, current):
                raise CheckpointDrift(previous, current)
            if time.monotonic() >= deadline:
                if previous is not None:
                    raise CheckpointDrift(previous, current)
                raise CheckpointError(f"Checkpoint expected screen {state}, observed {current}")
            last = current
            time.sleep(0.1)

    _, controls = expected(route[0]["screen"])
    exact_prefix = True
    for index, step in enumerate(route):
        refs = [ref for ref, name in controls.items() if name == step["target"]]
        if len(refs) != 1:
            raise CheckpointError("Checkpoint control is missing or ambiguous")
        ref = refs[0]
        if ref == "escape":
            escape()
        else:
            tap(ref)
        next_action = route[index + 1]["target"] if index + 1 < len(route) else required_action
        try:
            current, controls = expected(step["nextScreen"], step, next_action)
        except CheckpointDrift as error:
            if exact_prefix:
                error.observed_route = [*route[:index], {**step, "nextScreen": error.observed}]
            raise
        exact_prefix = exact_prefix and current == step["nextScreen"]
    return route[-1]["nextScreen"]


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
