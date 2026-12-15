"""Restore and verify checkpoints through driver and state ports."""

import time

from ..domain.checkpoints import MAX_STEPS, CheckpointDrift, CheckpointError, capture_route, params_map
from ..domain.checkpoints import candidates as candidates, remember as remember, stable_key as stable_key


def save_state(adapter, context):
    params = adapter.save(context)
    if params is None:
        return None
    return {"adapter": adapter.name, "params": params_map(params)}


def restore_state(adapter, context, state):
    if not isinstance(state, dict) or set(state) != {"adapter", "params"} or state["adapter"] != adapter.name:
        raise CheckpointError("Checkpoint belongs to another state adapter")
    adapter.restore(context, params_map(state["params"]))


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
