"""Build-to-build reuse for independently versioned fixture interactions."""

from ..domain import coverage
from ..domain.checkpoints import stable_key


def control_identity(action, row):
    verb = action["verb"]
    element = (action["selector"] if action.get("strategy") == "normalized-id"
               else row.get("id") or row.get("AXUniqueId") or action.get("selector", verb))
    return stable_key([element, verb, {key: value for key, value in action.items()
                                      if key not in ("selector", "strategy", "verb")}])


def mark(observation_rows, actions, versions, match, describe):
    interactions = {}
    controls = set()
    for name, action in actions.items():
        matches = match(observation_rows, action) if "selector" in action else []
        if len(matches) != 1:
            continue
        row = matches[0]
        element = row.get("id") or row.get("AXUniqueId")
        if not element:
            continue
        controls.add(element)
        revision = versions.get(element, {}).get(action["verb"])
        interactions[name] = {
            "identity": control_identity(action, row),
            "signature": stable_key([describe(row), action, revision]),
        }
    return interactions, controls


def changed_paths(previous, source, action):
    affected = []
    for journey in previous.get("journeys", {}).values():
        changed = [index for index, step in enumerate(journey["route"])
                   if (step["screen"], step["target"]) == (source, action)]
        if changed:
            affected.append({"journey": journey["name"], "steps": changed})
    return affected


def dependent_routes(previous, source, action, expected_destination=None):
    routes = {}
    for destination, route, choices in coverage.walks(previous["screens"], previous["start"], {}):
        candidates = [(destination, route)]
        candidates.extend((target, evidence.get("route", []))
                          for outcomes in choices.values() for target, evidence in outcomes.items())
        for target, steps in candidates:
            changed = [index for index, step in enumerate(steps)
                       if (step["screen"], step["target"]) == (source, action)
                       and (expected_destination is None or step["nextScreen"] == expected_destination)]
            if changed:
                routes[stable_key(steps)] = {"destination": target, "steps": changed}
    return list(routes.values())


def comparison(graph, previous):
    stale = [{**evidence, "fromScreen": evidence["screen"], "screen": screen, "action": action}
             for screen, choices in graph.get("staleInteractions", {}).items()
             for action, evidence in choices.items()]
    return {"fromBuild": previous["build"], "reverified": sum("reverified" in receipt for receipt in stale),
            "reused": sum(map(len, graph.get("inherited", {}).values())), "stale": stale}


def reuse(graph, previous, current, route):
    screen = graph["interactionScreens"][current]
    matches = [state for state, candidate in previous.get("interactionScreens", {}).items()
               if candidate["anchor"] == screen["anchor"]]
    if current in matches:
        source = current
    elif len(matches) == 1:
        source = matches[0]
    else:
        return
    before = previous["interactionScreens"][source]["actions"]
    lookup = {}
    for name, receipt in before.items():
        lookup.setdefault(receipt["identity"], []).append((name, receipt["signature"]))
    recycled = graph.setdefault("inherited", {}).setdefault(current, {})
    stale = graph.setdefault("staleInteractions", {}).setdefault(current, {})
    for key, receipt in screen["actions"].items():
        old = lookup.get(receipt["identity"])
        if (not old or len(old) != 1 or graph["screens"][current][key]
                or key in graph["blocked"].get(current, {})
                or key in graph.get("replayPending", {}).get(current, {})
                or key in graph.get("pendingScrollTimeouts", {}).get(current, {})):
            continue
        (old_action, signature), = old
        outcomes = previous["screens"][source].get(old_action, {})
        if not outcomes:
            continue
        if signature != receipt["signature"]:
            stale.setdefault(key, {"build": previous["build"], "screen": source,
                                   "action": old_action, "journeys": changed_paths(previous, source, old_action),
                                   "paths": dependent_routes(previous, source, old_action)})
            continue
        if key in graph.get("deferred", {}).get(current, ()):
            continue
        verified = graph["screens"][current][key]
        for target, evidence in outcomes.items():
            destination = current if target == source else target
            step = {"screen": current, "target": key, "nextScreen": destination}
            verified[destination] = {**evidence, "route": [*route, step]}
            graph["screens"].setdefault(destination, {})
            if destination not in graph["interactionScreens"]:
                graph.setdefault("inheritedCheckpoints", {})[destination] = None
            for field in ("observations", "identities", "screenEvidence"):
                if destination == target and target in previous.get(field, {}):
                    graph.setdefault(field, {}).setdefault(destination, previous[field][target])
        recycled[key] = {"build": previous["build"], "screen": source, "action": old_action}
