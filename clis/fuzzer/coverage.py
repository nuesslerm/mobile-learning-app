"""Track verified UI transitions and find the next unexplored control."""

from hashlib import sha256
import json


def observe(screens, state, controls):
    actions = screens.setdefault(state, {})
    for name in controls.values():
        actions.setdefault(name, {})
    return actions


def walks(screens, state, repeats):
    queue = [(state, [])]
    seen = {state}
    for current, route in queue:
        actions = {name: outcomes for name, outcomes in screens.get(current, {}).items()
                   if repeats.get((current, name), 0) < 2}
        yield current, route, actions
        for name, outcomes in actions.items():
            for target in outcomes:
                if target not in seen:
                    seen.add(target)
                    queue.append((target, [*route, {
                        "screen": current, "target": name, "nextScreen": target,
                    }]))


def frontier(screens, state, repeats):
    for current, route, actions in walks(screens, state, repeats):
        for name, outcomes in actions.items():
            if not outcomes:
                return current, name, route
    return None


def depth_first(screens, state, repeats):
    seen = set()

    def edges(current, route):
        if current not in seen:
            seen.add(current)
            for name, outcomes in screens.get(current, {}).items():
                if repeats.get((current, name), 0) < 2:
                    yield current, name, outcomes, route

    stack = [edges(state, [])]
    while stack:
        edge = next(stack[-1], None)
        if edge is None:
            stack.pop()
            continue
        current, name, outcomes, route = edge
        yield edge
        for target in reversed(outcomes):
            if target not in seen:
                step = {"screen": current, "target": name, "nextScreen": target}
                stack.append(edges(target, [*route, step]))


def depth_frontier(screens, state, repeats):
    return next(((current, name, route)
                 for current, name, outcomes, route in depth_first(screens, state, repeats)
                 if not outcomes), None)


def route_to_frontier(screens, state, repeats):
    next_action = frontier(screens, state, repeats)
    if next_action is None:
        return None
    _, name, route = next_action
    return route[0]["target"] if route else name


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
