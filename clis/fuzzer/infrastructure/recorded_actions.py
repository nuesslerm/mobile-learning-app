"""Export exact replay evidence and its static action backlinks from SQLite."""

import json
from pathlib import Path
from contextlib import closing
import sqlite3
from typing import Any

from ..domain.action_priority import RuntimeControl, canonical_route
from ..domain.recorded_actions import ActionIndex, MappedAction, RecordedAction
from .action_priority import map_control


def _index(mapping: dict[str, Any]) -> ActionIndex:
    if mapping.get("schema") != "fuzzer-interaction-map/1":
        raise ValueError("Expected a fuzzer-interaction-map/1 document")
    graph = mapping["graph"]
    edges = {row["action"]: row for row in graph["edges"]}
    nodes = {row["id"]: row for row in graph["nodes"]}
    candidates: list[MappedAction] = []
    for action in mapping["interactions"]:
        selector = map_control(action)
        edge = edges[action["id"]]
        source = nodes[edge["from"]]
        if (selector is None or action.get("event") in ("onSubmit", "onSubmitEditing")
                or (source["route"] is None and source.get("entryMode") != "sidebar")):
            continue
        destination = nodes.get(edge["to"], {})
        target = destination.get("route")
        kind = destination.get("state", {}).get("kind")
        if kind == "base" and target is not None:
            effect = "route"
        elif kind in ("local", "zustand", "animated", "overlay", "render"):
            effect = "state"
        else:
            effect = "unresolved"
        candidates.append(MappedAction(action["id"], source["route"], target, effect, selector))
    return ActionIndex(candidates)


def _snapshot(db: sqlite3.Connection, crawl: str, fingerprint: str) -> dict[str, Any]:
    row = db.execute("""
        SELECT json_extract(identity, '$.route'), observation, screenshot, screenshot_sha256
        FROM snapshots WHERE crawl=? AND fingerprint=?
    """, (crawl, fingerprint)).fetchone()
    if row is None:
        return {"fingerprint": fingerprint, "route": None, "images": []}
    route, observation, source, digest = row
    screenshots = [
        {"artifact": archive, "member": member, "sha256": sha}
        for archive, member, sha in db.execute("""
            SELECT archive, member, sha256 FROM screenshot_members
            WHERE source=? AND source_sha256=? ORDER BY archive, member
        """, (source, digest))
    ] if source and digest else []
    return {"fingerprint": fingerprint, "route": canonical_route(route) if route else None,
            "observation": observation, "images": screenshots}


def _runtime_step(db: sqlite3.Connection, crawl: str, step: dict[str, Any], replayed: bool,
                  index: ActionIndex) -> dict[str, Any]:
    source, action, destination = (step[field] for field in ("screen", "target", "nextScreen"))
    before, after = _snapshot(db, crawl, source), _snapshot(db, crawl, destination)
    row = db.execute("""
        SELECT i.definition, EXISTS(
            SELECT 1 FROM transitions t WHERE t.crawl=i.crawl AND t.source=i.screen AND t.action=i.action AND t.destination=?
        ) FROM interactions i WHERE i.crawl=? AND i.screen=? AND i.action=?
    """, (destination, crawl, source, action)).fetchone()
    control: RuntimeControl | None = None
    if row is not None:
        definition = json.loads(row[0])
        strategy, selector, verb = (definition.get(key) for key in ("strategy", "selector", "verb"))
        if isinstance(strategy, str) and isinstance(selector, str) and isinstance(verb, str):
            control = {"strategy": strategy, "selector": selector, "verb": verb}
    observed = bool(row and row[1])
    matches = index.match(RecordedAction(before["route"], after["route"], source, destination, control, observed, replayed))
    return {"action": action, "control": control, "before": before, "after": after,
            "observed": observed, "staticActions": matches}


def replay_links(database: Path, mapping: dict[str, Any], requested: list[str]) -> dict[str, Any]:
    index = _index(mapping)
    paths: list[dict[str, Any]] = []
    backlinks: dict[str, list[dict[str, Any]]] = {}
    with closing(sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        for run, crawl, verdict, report in db.execute("""
            SELECT id, crawl, verdict, report FROM runs
            WHERE kind='replay' AND json_type(report, '$.route')='array'
            ORDER BY id
        """):
            if requested and run not in requested:
                continue
            receipt = json.loads(report)
            route = receipt["route"]
            if not all(isinstance(step, dict) and all(isinstance(step.get(key), str) and step[key]
                           for key in ("screen", "target", "nextScreen")) for step in route):
                continue
            replayed = bool(verdict == "pass" and receipt.get("replayedSteps") == len(route)
                            and route and receipt.get("screen") == route[-1]["nextScreen"])
            recordings = [{"file": file, "bundle": bundle} for file, bundle in db.execute(
                "SELECT file, bundle FROM recordings WHERE run=? ORDER BY file", (run,),
            )]
            steps = [_runtime_step(db, crawl, step, replayed, index) for step in route]
            for position, step in enumerate(steps):
                for match in step["staticActions"]:
                    backlinks.setdefault(match["candidate"], []).append(
                        {"run": run, "position": position, "status": match["status"]},
                    )
            path = {"id": run, "crawl": crawl, "verdict": verdict, "verified": replayed,
                    "replayedSteps": receipt.get("replayedSteps"), "durationMs": receipt.get("pathDurationMs"),
                    "recordings": recordings, "steps": steps}
            paths.append(path)
    missing = set(requested) - {path["id"] for path in paths}
    if missing:
        raise ValueError("No complete ordered route receipt for " + ", ".join(sorted(missing)))
    return {"schema": "fuzzer-replay-links/1", "paths": paths, "actions": backlinks}
