"""Prioritize navigation checks with previously observed route and action costs."""

from collections import defaultdict
import json
import sqlite3
from statistics import median


def canonical(route):
    if not route:
        return None
    if route == "/mla-tamagui" or route.startswith("/mla-tamagui/"):
        route = route.removeprefix("/mla-tamagui")
    return route.rstrip("/") or "/"


def evidence(database):
    history = defaultdict(list)
    failures = set()
    routes = set()
    if database is None:
        return history, failures, routes
    with sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True) as db:
        rows = db.execute("""
            WITH shortest AS (
                SELECT p.crawl, p.destination, MIN(COALESCE(depth.steps, 0)) AS steps
                FROM paths p LEFT JOIN (
                    SELECT crawl, path, COUNT(*) AS steps FROM path_steps GROUP BY crawl, path
                ) depth ON depth.crawl=p.crawl AND depth.path=p.id
                WHERE p.kind='shortest'
                GROUP BY p.crawl, p.destination
            )
            SELECT t.crawl, t.source, t.action, t.destination,
                   json_extract(i.definition, '$.selector'),
                   json_extract(s.identity, '$.route'), json_extract(d.identity, '$.route'),
                   json_extract(t.evidence, '$.durationMs'), shortest.steps
            FROM transitions t
            JOIN interactions i ON i.crawl=t.crawl AND i.screen=t.source AND i.action=t.action
            JOIN snapshots s ON s.crawl=t.crawl AND s.fingerprint=t.source
            JOIN snapshots d ON d.crawl=t.crawl AND d.fingerprint=t.destination
            LEFT JOIN shortest ON shortest.crawl=t.crawl AND shortest.destination=t.source
        """)
        for crawl, source, action, destination, selector, from_route, to_route, duration, depth in rows:
            from_route, to_route = canonical(from_route), canonical(to_route)
            routes.update(route for route in (from_route, to_route) if route is not None)
            if not selector:
                continue
            history[selector, from_route, to_route].append({
                "crawl": crawl, "source": source, "action": action, "destination": destination,
                "durationMs": duration, "restoreSteps": depth,
            })
        for (report,) in db.execute("""
            SELECT report FROM runs
            WHERE json_extract(report, '$.schema')='sidebar-navigation-audit/1'
               OR json_type(report, '$.verification')='object'
        """):
            result = json.loads(report)
            for check in result.get("navigationChecks", []):
                if str(check.get("result", "")).startswith("root-menu-"):
                    failures.add((check.get("entry"), check.get("childAction") or None))
            check = result.get("verification", {})
            if str(check.get("outcome", "")).startswith("root-menu-"):
                failures.add((check.get("entrySelector"), check.get("childSelector")))
    return history, failures, routes


def selector(reference):
    return ((reference or {}).get("selector") or {}).get("value")


def rank(planned, database=None, *, task_routes=(), changed=(), limit=None):
    if limit is not None and limit < 1:
        raise ValueError("--limit must be positive")
    history, failures, routes = evidence(database)
    ranked = []
    for case in planned["checks"]:
        if not case["runnable"] or case["kind"] != "sidebar-child-return":
            continue
        entry, child = selector(case["entry"]), selector(case["interaction"])
        from_route, to_route = case["route"], case["target"]
        examples = history.get((child, from_route, to_route), [])
        durations = [item["durationMs"] for item in examples if item["durationMs"] is not None]
        restore = [item["restoreSteps"] for item in examples if item["restoreSteps"] is not None]
        action_ms = round(median(durations)) if durations else 750
        restore_steps = round(median(restore)) if restore else 1
        milliseconds = 2_500 + max(1, restore_steps) * 650 + max(100, action_ms)
        weights = {"sidebar-return": 4}
        if (entry, child) in failures:
            weights["regression"] = 8
        elif (entry, None) in failures:
            weights["affected-root"] = 3
        if from_route in task_routes or to_route in task_routes:
            weights["task"] = 6
        if any(case[key]["source"]["path"] in changed for key in ("entry", "interaction")):
            weights["changed-source"] = 5
        if to_route not in routes:
            weights["unseen-route"] = 3
        ranked.append({
            **case,
            "priority": {
                "score": round(sum(weights.values()) * 1_000 / milliseconds, 4),
                "weights": weights, "estimatedMs": milliseconds,
                "observedTransitionCount": len(examples),
            },
            "priorTransitions": sorted(
                examples, key=lambda row: (row["crawl"], row["source"], row["action"], row["destination"]),
            )[:5],
        })
    ranked.sort(key=lambda case: (-case["priority"]["score"], case["id"]))
    selected = []
    slots = len(ranked) if limit is None else min(limit, len(ranked))
    for position in range(slots):
        unknown = next((index for index, row in enumerate(ranked)
                        if row["priority"]["observedTransitionCount"] == 0), None)
        reserved = (position + 1) % 5 == 0 and unknown is not None
        row = ranked.pop(unknown if reserved else 0)
        selected.append({**row, "selection": "unseen-action" if reserved else "priority"})
    return selected
