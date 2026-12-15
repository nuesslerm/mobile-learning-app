"""Track verified UI transitions and find the next unexplored control."""

from collections import defaultdict
from collections.abc import Callable, Mapping, Sequence
from hashlib import sha256
import json
from typing import Any

from ..domain.checkpoints import capture_route


def observe(screens, state, controls):
    actions = screens.setdefault(state, {})
    for name in controls.values():
        actions.setdefault(name, {})
    return actions


def walks(screens, state, repeats, *, skipped_outcomes=()):
    queue = [(state, [])]
    seen = {state}
    for current, route in queue:
        actions = {name: outcomes for name, outcomes in screens.get(current, {}).items()
                   if repeats.get((current, name), 0) < 2}
        yield current, route, actions
        for name, outcomes in actions.items():
            for target in outcomes:
                if target not in seen and (current, name, target) not in skipped_outcomes:
                    seen.add(target)
                    queue.append((target, [*route, {
                        "screen": current, "target": name, "nextScreen": target,
                    }]))


def frontier(screens, state, repeats, *, revisit=None):
    revisit = revisit or {}
    for current, route, actions in walks(screens, state, repeats):
        for name, outcomes in actions.items():
            if not outcomes or name in revisit.get(current, {}):
                return current, name, route
    return None


def depth_first(screens, state, repeats, *, prefer=(), skipped_outcomes=()):
    seen = set()

    def priority(name):
        return next((rank for rank, prefix in enumerate(prefer) if name.startswith(prefix)), len(prefer))

    def edges(current, route):
        if current not in seen:
            seen.add(current)
            actions = screens.get(current, {})
            for name in sorted(actions, key=priority) if prefer else actions:
                if repeats.get((current, name), 0) < 2:
                    yield current, name, actions[name], route

    stack = [edges(state, [])]
    while stack:
        edge = next(stack[-1], None)
        if edge is None:
            stack.pop()
            continue
        current, name, outcomes, route = edge
        yield edge
        for target in reversed(outcomes):
            if target not in seen and (current, name, target) not in skipped_outcomes:
                step = {"screen": current, "target": name, "nextScreen": target}
                stack.append(edges(target, [*route, step]))


def depth_frontier(screens, state, repeats, *, prefer=(), skipped_outcomes=(), revisit=None):
    revisit = revisit or {}
    return next(((current, name, route)
                 for current, name, outcomes, route in depth_first(screens, state, repeats, prefer=prefer,
                                                                  skipped_outcomes=skipped_outcomes)
                 if not outcomes or name in revisit.get(current, {})), None)


def ranked_frontier(
    screens: Mapping[str, Mapping[str, Any]], state: str, repeats: Mapping[tuple[str, str], int], *,
    prefer: Sequence[str] = (), skipped_outcomes: Sequence[tuple[str, str, str]] | set[tuple[str, str, str]] = (),
    live_checkpoint: str | None = None, revisit: Mapping[str, Mapping[str, Any]] | None = None,
    score: Callable[[str, str], float] | None = None, reserve_unranked: bool = False,
) -> tuple[str, str, list[dict[str, str]]] | None:
    revisit = revisit or {}
    live_steps = {}
    if live_checkpoint is not None and live_checkpoint != state:
        live_steps = {screen: len(route) for screen, route, _ in
                      walks(screens, live_checkpoint, repeats, skipped_outcomes=skipped_outcomes)}

    def cost(task):
        current, name, route = task
        priority = next((index for index, prefix in enumerate(prefer) if name.startswith(prefix)), len(prefer))
        penalty = 2 if prefer and priority == len(prefer) else 0
        live = current == live_checkpoint
        restore_steps = 0 if live else len(route)
        if live_steps and not live:
            reset_steps = len(route) + 1
            restore_steps = min(reset_steps, live_steps.get(current, reset_steps))
        weight = score(current, name) if score is not None else 0
        reserve = bool(weight) if reserve_unranked else False
        return reserve, -weight / (1 + restore_steps), restore_steps + penalty, priority, not live, len(route), name, current

    tasks = ((current, name, route)
             for current, route, actions in walks(screens, state, repeats, skipped_outcomes=skipped_outcomes)
             for name, outcomes in actions.items() if not outcomes or name in revisit.get(current, {}))
    return min(tasks, key=cost, default=None)


def route_to_frontier(screens, state, repeats):
    next_action = frontier(screens, state, repeats)
    if next_action is None:
        return None
    _, name, route = next_action
    return route[0]["target"] if route else name


def detached_candidates(graph):
    screens = graph["screens"]
    root = graph.get("start")
    reachable = {screen: route for screen, route, _ in walks(screens, root, {})}
    pending = {}
    for screen, actions in screens.items():
        if screen in reachable:
            continue
        excluded = set().union(*(graph.get(field, {}).get(screen, ()) for field in
                                 ("blocked", "deferred", "replayPending", "pendingScrollTimeouts")))
        count = sum(not outcomes and name not in excluded for name, outcomes in actions.items())
        if count:
            pending[screen] = count

    routes = defaultdict(list)
    outcomes = (destinations for actions in screens.values() for destinations in actions.values())
    historical = (entry.get("priorOutcomes", {}) for entry in graph.get("replayDrift", ()))
    for collection in (outcomes, historical):
        for destinations in collection:
            for destination, evidence in destinations.items():
                if destination in pending and (route := evidence.get("route")):
                    routes[destination].append(route)

    witnesses = {}
    affected = defaultdict(set)
    attributed = set()
    for destination, paths in routes.items():
        for route in paths:
            if (capture_route(route, max_steps=len(route)) != route or route[0]["screen"] != root
                    or route[-1]["nextScreen"] != destination):
                continue
            for index, step in enumerate(route):
                screen, action, target = (step[field] for field in ("screen", "target", "nextScreen"))
                if target in screens.get(screen, {}).get(action, {}):
                    continue
                edge = screen, action, target
                if screen in reachable and action in graph["actions"]:
                    affected[edge].add(destination)
                    attributed.add(destination)
                    if edge not in witnesses or index + 1 < len(witnesses[edge]):
                        witnesses[edge] = route[:index + 1]
                break

    detached = {screen: actions for screen, actions in screens.items() if screen not in reachable}
    targets = {target for _, _, target in witnesses}
    gained = {target: sum(pending.get(screen, 0) for screen, _, _ in walks(detached, target, {}))
              for target in targets}
    candidates = []
    for (screen, action, target), witness in witnesses.items():
        screens_affected = affected[(screen, action, target)]
        candidate = {"source": screen, "action": action, "destination": target,
                     "definition": graph["actions"][action], "shortestWitness": witness,
                     "immediatelyReachableActions": gained[target],
                     "pendingActions": sum(pending[state] for state in screens_affected),
                     "dependentScreens": len(screens_affected)}
        if len(reachable[screen]) + 1 < len(witness):
            candidate["shorterApproach"] = [*reachable[screen], witness[-1]]
        candidates.append(candidate)
    candidates.sort(key=lambda item: (-item["immediatelyReachableActions"], -item["pendingActions"],
                                      len(item["shortestWitness"]),
                                      item["source"], item["action"], item["destination"]))
    return {"detachedPendingActions": sum(pending.values()),
            "attributedPendingActions": sum(pending[state] for state in attributed),
            "candidateCount": len(candidates), "candidates": candidates}


def merge_coverage(screens, other):
    for state, actions in other.items():
        known = screens.setdefault(state, {})
        for name, outcomes in actions.items():
            previous = known.setdefault(name, {})
            for target, recording in outcomes.items():
                previous.setdefault(target, recording)


def reuse_reachable(graph, peers, start, route):
    queue = [(start, route)]
    seen = {step["screen"] for step in route}
    shared = graph.setdefault("shared", {})
    for current, prefix in queue:
        if current in seen:
            continue
        seen.add(current)
        local = graph["screens"].setdefault(current, {})
        sources = {}
        conflicts = set()
        for peer in peers:
            for name, outcomes in peer["screens"].get(current, {}).items():
                graph["actions"].setdefault(name, peer["actions"][name])
                if local.setdefault(name, {}) or not outcomes:
                    continue
                if any(name in graph.get(field, {}).get(current, {})
                       for field in ("blocked", "replayPending", "pendingScrollTimeouts")):
                    continue
                _, known = sources.setdefault(name, (peer, outcomes))
                if known.keys() != outcomes.keys():
                    conflicts.add(name)
        for name, (peer, outcomes) in sources.items():
            if name in conflicts:
                continue
            for target, evidence in outcomes.items():
                step = {"screen": current, "target": name, "nextScreen": target}
                local[name][target] = {**evidence, "route": [*prefix, step]}
                for field in ("observations", "identities", "screenEvidence"):
                    if target in peer.get(field, {}):
                        graph[field].setdefault(target, peer[field][target])
            shared.setdefault(current, {})[name] = peer["fixture"]
        for name, outcomes in local.items():
            for target in outcomes:
                if target not in seen:
                    step = {"screen": current, "target": name, "nextScreen": target}
                    queue.append((target, [*prefix, step]))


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
