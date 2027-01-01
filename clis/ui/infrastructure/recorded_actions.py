"""Export saved path evidence and its static action backlinks from SQLite."""

from collections import Counter
from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
from typing import Any

from ..domain.action_priority import RuntimeControl, canonical_route
from ..domain.recorded_actions import ActionIndex, MappedAction, RecordedAction
from .action_priority import map_control
from .paths import write_document


def _index(mapping: dict[str, Any]) -> ActionIndex:
    if mapping.get("schema") != "fuzzer-interaction-map/1":
        raise ValueError("Expected a fuzzer-interaction-map/1 document")
    graph = mapping["graph"]
    edges = {row["action"]: row for row in graph["edges"]}
    nodes = {row["id"]: row for row in graph["nodes"]}
    candidates: list[MappedAction] = []
    for action in mapping["interactions"]:
        control = action.get("selector") or {}
        parts = control.get("templateParts")
        template = (parts if control.get("strategy") == "id" and isinstance(parts, list)
                    and len(parts) == 2 and all(isinstance(part, str) for part in parts) and parts[0]
                    and "value" not in control else None)
        selector = map_control(action, template_prefix=template[0] if template else None)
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
        elif kind == "external":
            effect = "external"
        else:
            effect = "unresolved"
        candidates.append(MappedAction(action["id"], source["route"], target, effect, selector,
                                       template_suffix=template[1] if template else None))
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


def _observed_shard(db: sqlite3.Connection, crawl: str, index: ActionIndex) -> dict[str, Any]:
    steps: list[dict[str, Any]] = []
    step_ids: dict[tuple[str, str, str], int] = {}
    paths: dict[str, dict[str, Any]] = {}
    for path, kind, name, end, position, source, action, destination in db.execute("""
        SELECT p.id, p.kind, p.name, p.destination, s.position, s.source, s.action, s.destination
        FROM paths p LEFT JOIN path_steps s ON s.crawl=p.crawl AND s.path=p.id
        WHERE p.crawl=? ORDER BY p.id, s.position
    """, (crawl,)):
        saved = paths.setdefault(path, {"id": path, "kind": kind, "name": name, "destination": end, "steps": []})
        if position is None:
            continue
        if position != len(saved["steps"]):
            raise ValueError(f"Saved path {path} in crawl {crawl} has a missing step")
        key = (source, action, destination)
        if key not in step_ids:
            step_ids[key] = len(steps)
            step = {"screen": source, "target": action, "nextScreen": destination}
            steps.append(_runtime_step(db, crawl, step, False, index))
        saved["steps"].append(step_ids[key])
    return {"schema": "fuzzer-observed-paths-shard/1", "crawl": crawl, "steps": steps, "paths": list(paths.values())}


def observed_links(database: Path, mapping: dict[str, Any], directory: Path) -> dict[str, Any]:
    index = _index(mapping)
    shards: list[dict[str, Any]] = []
    backlinks: dict[str, list[dict[str, Any]]] = {}
    path_count = step_references = distinct_steps = 0
    with closing(sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("BEGIN")
        for crawl, fixture, platform, build in db.execute("""
            SELECT id, fixture, platform, build FROM crawls
            WHERE EXISTS(SELECT 1 FROM paths WHERE paths.crawl=crawls.id) ORDER BY fixture, platform, build
        """):
            shard = _observed_shard(db, crawl, index)
            key = sha256(json.dumps(shard, sort_keys=True, ensure_ascii=False).encode()).hexdigest()
            counts: Counter[str] = Counter()
            for path in shard["paths"]:
                candidates = {match["candidate"] for position in path["steps"]
                              for match in shard["steps"][position]["staticActions"]}
                counts.update(candidates)
                step_references += len(path["steps"])
            for candidate, count in sorted(counts.items()):
                backlinks.setdefault(candidate, []).append({"shard": key, "paths": count})
            path_count += len(shard["paths"])
            distinct_steps += len(shard["steps"])
            shards.append({"key": key, "crawl": crawl, "fixture": fixture, "platform": platform,
                           "build": build, "paths": len(shard["paths"])})
            write_document(directory / f"{key}.json", shard)
    manifest = {"schema": "fuzzer-observed-paths/1", "shards": shards, "actions": backlinks,
                "counts": {"paths": path_count, "steps": distinct_steps, "stepReferences": step_references}}
    write_document(directory / "index.json", manifest)
    return manifest
