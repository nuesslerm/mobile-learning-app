"""Adapt a static graph and a crawl database to action priorities."""

import json
from math import isfinite
from pathlib import Path
import sqlite3
from typing import Any, cast

from ..domain.action_priority import Candidate, Observation, Priority, PriorityIndex, RuntimeControl, canonical_route, prioritize


_TAP = {None, "href", "onAccessibilityTap", "onBack", "onOpen", "onPress", "onSelect", "onToggle"}
_INPUT = {"onChange", "onChangeText", "onSubmit"}


def map_control(action: dict[str, Any], *, template_prefix: str | None = None) -> RuntimeControl | None:
    selector = action.get("selector") or {}
    strategy, value = selector.get("strategy"), selector.get("value", template_prefix)
    if strategy not in ("id", "text") or not isinstance(value, str) or not value:
        return None
    if strategy == "text" and action.get("route") is None:
        return None
    event = action.get("event")
    if event in _TAP:
        verb = "tap-on"
    elif event in _INPUT:
        verb = "input-text"
    else:
        return None
    return {"strategy": strategy, "selector": value, "verb": verb}


def _observations(database: Path) -> list[Observation]:
    with sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True) as db:
        return [
            Observation(canonical_route(route), {"strategy": strategy, "selector": selector, "verb": verb}, duration, depth)
            for route, strategy, selector, verb, duration, depth in db.execute("""
                WITH shortest AS (
                    SELECT p.crawl, p.destination, MIN(COALESCE(depth.steps, 0)) AS steps
                    FROM paths p LEFT JOIN (
                        SELECT crawl, path, COUNT(*) AS steps FROM path_steps GROUP BY crawl, path
                    ) depth ON depth.crawl=p.crawl AND depth.path=p.id
                    WHERE p.kind='shortest'
                    GROUP BY p.crawl, p.destination
                )
                SELECT json_extract(s.identity, '$.route'),
                       json_extract(i.definition, '$.strategy'), json_extract(i.definition, '$.selector'),
                       json_extract(i.definition, '$.verb'), json_extract(t.evidence, '$.durationMs'), shortest.steps
                FROM transitions t
                JOIN interactions i ON i.crawl=t.crawl AND i.screen=t.source AND i.action=t.action
                JOIN snapshots s ON s.crawl=t.crawl AND s.fingerprint=t.source
                LEFT JOIN shortest ON shortest.crawl=t.crawl AND shortest.destination=t.source
            """) if route and strategy in ("id", "text") and selector and verb
        ]


def rank_map(mapping: dict[str, Any], database: Path, changed: set[str]) -> list[Priority]:
    graph = mapping["graph"]
    edges = {edge["action"]: edge for edge in graph["edges"]}
    nodes = {node["id"]: node for node in graph["nodes"]}
    candidates: list[Candidate] = []
    for action in mapping["interactions"]:
        edge = edges[action["id"]]
        node = nodes.get(edge["to"], {})
        state = node.get("state", {}).get("kind")
        if state == "base" and node.get("route") != action.get("route"):
            impact = "navigation"
        elif action.get("stateEffect") or state in ("overlay", "render"):
            impact = "state"
        elif str(action.get("event") or "").startswith("gesture-"):
            impact = "gesture"
        else:
            impact = "control"
        candidates.append(Candidate(action["id"], action["route"], map_control(action),
                                    action["source"]["path"], edge["resolution"], impact))
    return prioritize(candidates, _observations(database), changed)


def load_priorities(path: Path) -> PriorityIndex:
    document: Any = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(document, dict) or document.get("schema") != "fuzzer-interaction-map/1":
        raise ValueError("A ranked map requires a fuzzer-interaction-map/1 document")
    rows = document.get("priorities")
    if not isinstance(rows, list) or not rows:
        raise ValueError("Generate map priorities with interaction-map --rank-against")
    for row in rows:
        if not isinstance(row, dict):
            raise ValueError("Invalid action priority")
        route, control, score = row.get("route"), row.get("control"), row.get("score")
        if ((route is not None and not isinstance(route, str)) or type(score) not in (int, float)
                or not isfinite(score) or score < 0):
            raise ValueError("Invalid action priority route or score")
        if control is not None and (
            not isinstance(control, dict) or control.get("strategy") not in ("id", "text")
            or not isinstance(control.get("selector"), str) or control.get("verb") not in ("tap-on", "input-text")
        ):
            raise ValueError("Invalid action priority control")
    return PriorityIndex(cast(list[Priority], rows))
