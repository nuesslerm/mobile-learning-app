"""Translate saved fuzzer graphs to the SQLite store document format."""

import json
from hashlib import sha256
from pathlib import Path

from ..domain import checkpoints
from ..domain import coverage


def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def step(edge):
    return {"source": edge["screen"], "action": edge["target"], "destination": edge["nextScreen"]}


def path(kind, destination, route, name=None, completion=None):
    value = {"kind": kind, "name": name, "destination": destination,
             "completion": encode(completion) if completion else None,
             "steps": [step(edge) for edge in route]}
    return {"id": checkpoints.stable_key(value), **value}


def crawl_identity(graph):
    identity = {key: graph[key] for key in ("fixture", "platform", "build")}
    identity["id"] = checkpoints.stable_key([graph["schema"], graph["platform"], graph["build"], graph["fixture"]])
    return identity


def document(graph, store):
    identity = crawl_identity(graph)
    snapshots = []
    observations = []
    interactions = []
    transitions = []
    paths = {}
    evidence = dict(graph.get("screenEvidence", {}))
    root = Path(store).resolve()
    screenshot_root = root / "crawl-screenshots"
    for fingerprint in graph["screens"]:
        prior = evidence.get(fingerprint, {})
        if not prior.get("screenshot"):
            conventional = (screenshot_root / identity["id"] / f"{fingerprint}.png").resolve()
            if conventional.is_relative_to(screenshot_root) and conventional.is_file():
                evidence[fingerprint] = {**prior, "screenshot": conventional.relative_to(root).as_posix()}
    for fingerprint, actions in graph["screens"].items():
        observation = graph["observations"].get(fingerprint)
        screenshot = evidence.get(fingerprint, {}).get("screenshot")
        screenshot_hash = None
        if screenshot:
            picture = (root / screenshot).resolve()
            if picture.is_relative_to(screenshot_root) and picture.is_file():
                screenshot_hash = sha256(picture.read_bytes()).hexdigest()
        snapshots.append({"fingerprint": fingerprint, "observation": observation, "screenshot": screenshot,
                          "screenshotSha256": screenshot_hash,
                          "identity": encode(graph["identities"].get(fingerprint, {}))})
        if observation:
            filename = (root / "observations" / f"{observation}.json").resolve()
            if filename.is_relative_to(root / "observations") and filename.is_file():
                observations.append({"digest": observation, "hierarchy": filename.read_text(encoding="utf-8")})
        blocked = graph["blocked"].get(fingerprint, {})
        deferred = graph.get("deferred", {}).get(fingerprint, ())
        for name, outcomes in actions.items():
            status = "verified" if outcomes else "blocked" if name in blocked else "occluded" if name in deferred else "pending"
            stale = graph.get("staleInteractions", {}).get(fingerprint, {}).get(name)
            replay_drift = graph.get("replayPending", {}).get(fingerprint, {}).get(name)
            scroll_timeout = graph.get("pendingScrollTimeouts", {}).get(fingerprint, {}).get(name)
            reason = blocked.get(name) or replay_drift or scroll_timeout or (
                "Interaction changed since the previous build" if stale and not outcomes else None)
            interactions.append({"screen": fingerprint, "action": name, "status": status,
                                 "definition": encode(graph["actions"][name]), "reason": reason})
            for target, result in outcomes.items():
                transitions.append({
                    "step": {"source": fingerprint, "action": name, "destination": target},
                    "evidence": encode(result), "beforeScreenshot": result.get("beforeScreenshot", screenshot),
                    "afterScreenshot": result.get("screenshot", evidence.get(target, {}).get("screenshot")),
                })
                if "route" in result:
                    saved = path("recorded", target, result["route"])
                    paths[saved["id"]] = saved
    if graph.get("start"):
        for fingerprint, route, _ in coverage.walks(graph["screens"], graph["start"], {}):
            saved = path("shortest", fingerprint, route)
            paths[saved["id"]] = saved
    journeys = list(graph.get("journeys", {}).values())
    for deviation in graph.get("replayDrift", ()):
        journeys.extend(deviation["journeys"].values())
        for target, result in deviation["priorOutcomes"].items():
            saved = path("recorded", target, result["route"])
            paths[saved["id"]] = saved
    journeys.extend(receipt for history in graph.get("journeyReplays", {}).values()
                    for receipt in history if receipt["met"])
    for result in journeys:
        receipt = {key: value for key, value in result.items()
                   if key not in ("name", "screen", "route", "pathDurationMs")}
        saved = path("journey", result["screen"], result["route"], result["name"], receipt)
        paths[saved["id"]] = saved
    return {"identity": identity, "start": graph.get("start"), "graph": encode(graph), "snapshots": snapshots,
            "observations": observations, "interactions": interactions, "transitions": transitions,
            "paths": list(paths.values())}
