"""Track verified UI transitions and find the next unexplored control."""

from hashlib import sha256
import json


def observe(screens, state, controls):
    actions = screens.setdefault(state, {})
    for name in controls.values():
        actions.setdefault(name, {})
    return actions


def route_to_frontier(screens, state, repeats):
    queue = [(state, None)]
    seen = {state}
    for current, first in queue:
        for name, outcomes in screens.get(current, {}).items():
            if repeats.get((current, name), 0) >= 2:
                continue
            if not outcomes:
                return first or name
            for target in outcomes:
                if target not in seen:
                    queue.append((target, first or name))
                    seen.add(target)
    return None


def merge_coverage(screens, other):
    for state, actions in other.items():
        known = screens.setdefault(state, {})
        for name, outcomes in actions.items():
            previous = known.setdefault(name, {})
            for target, recording in outcomes.items():
                previous.setdefault(target, recording)


def summarize_route(actions, screens, routes, recording):
    steps = [(a["screen"], a["target"], a["nextScreen"]) for a in actions if "nextScreen" in a and not a.get("stillLoading")]
    fresh = {(state, name, target) for state, name, target in steps
             if target not in screens.get(state, {}).get(name, {})}
    summary = {"newTransitions": len(fresh), "repeatedTransitions": len(steps) - len(fresh)}
    if actions and actions[-1].get("stillLoading"):
        summary["pendingNavigation"] = {"screen": actions[-1]["screen"], "target": actions[-1]["target"]}
    elif steps:
        key = sha256(json.dumps(steps, separators=(",", ":")).encode()).hexdigest()
        summary["route"] = key
        if key in routes:
            summary["previousRecording"] = routes[key]
        else:
            routes[key] = recording
    return summary
