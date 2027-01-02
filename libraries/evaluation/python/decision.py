"""Predeclared matched Reader comparison, separate from exploratory rankings."""

import json
from statistics import median
from math import ceil, isfinite
from libraries.evaluation.python.ledger import Ledger
from libraries.evaluation.python.plan import digest, encode, require

CHECKS = ("correctness", "generated", "structure", "beginner")
TIMES = ("usableMs", "completionMs")


def propose(before: dict, after: dict, hypothesis: str, window: list) -> dict:
    require(before != after and hypothesis.strip(), "need a change and hypothesis")
    require(len(set(window)) == len(window) >= 2, "need distinct matched observations")
    return dict(
        before=before,
        after=after,
        hypothesis=hypothesis,
        window=window,
        checks=list(CHECKS),
        minimumReduction=0.1,
        patience=2,
        objectives=dict(usableMs=10000, completionMs=20000, p95=45000),
    )


def compare(plan: dict, rows: list) -> tuple[str, bool]:
    pairs = {key: {} for key in plan["window"]}
    for r in rows:
        key, side = r["match"], r["config"]
        if key not in pairs or side not in ("before", "after") or side in pairs[key]:
            return "invalid comparison", False
        if (
            r["identity"] != digest(plan[side])
            or r.get("reused")
            or r.get("exploratory")
        ):
            return "ineligible observation", False
        pairs[key][side] = r["card"]
    if any(len(p) != 2 for p in pairs.values()):
        return "insufficient matches", False
    if any(p["before"].get("step") != p["after"].get("step") for p in pairs.values()):
        return "mismatched steps", False
    for r in rows:
        card = r["card"]
        if (
            card.get("step") not in (1, 2)
            or any(type(card.get(k)) is not bool for k in plan["checks"])
            or any(
                type(card.get(t)) not in (int, float)
                or not isfinite(card[t])
                or card[t] < 0
                for t in TIMES
            )
        ):
            return "missing required score", False
        if r["config"] == "after" and (
            not all(card[k] for k in plan["checks"])
            or card.get("regression")
            or card.get("unnecessaryRevision")
            or (
                card["step"] > 1
                and (
                    card.get("retained") is not True or card.get("applied") is not True
                )
            )
        ):
            return "failed regression gate", False
    improved = any(not p["before"][k] for p in pairs.values() for k in plan["checks"])
    target = plan["objectives"]
    met = True
    for t in TIMES:
        values = sorted(p["after"][t] for p in pairs.values())
        old, new = median(p["before"][t] for p in pairs.values()), median(values)
        if new > old:
            return "latency regression", False
        if new < old and new <= old * (1 - plan["minimumReduction"]):
            improved = True
        met &= new <= target[t]
        if t == "completionMs":
            met &= values[ceil(len(values) * 0.95) - 1] <= target["p95"]
    return ("promote" if improved else "no meaningful gain"), met


class Decisions:
    def __init__(self, ledger: Ledger, incumbent: dict) -> None:
        self.ledger = ledger
        with ledger.transaction() as db:
            db.execute(
                "CREATE TABLE IF NOT EXISTS selection (id INTEGER PRIMARY KEY, active TEXT, previous TEXT, misses INTEGER)"
            )
            db.execute(
                "INSERT OR IGNORE INTO selection VALUES(1,?,NULL,0)",
                (encode(incumbent),),
            )
            db.execute(
                "CREATE TABLE IF NOT EXISTS proposals (id TEXT PRIMARY KEY, plan TEXT, decision TEXT)"
            )

    def register(self, plan: dict) -> str:
        key = digest(plan)
        with self.ledger.transaction() as db:
            require(
                plan
                == propose(
                    plan["before"], plan["after"], plan["hypothesis"], plan["window"]
                ),
                "invalid comparison plan",
            )
            require(
                db.execute("SELECT active FROM selection").fetchone()[0]
                == encode(plan["before"]),
                "incumbent changed",
            )
            db.execute(
                "INSERT OR IGNORE INTO proposals VALUES(?,?,NULL)", (key, encode(plan))
            )
        return key

    def decide(self, key: str, rows: list, remaining: int) -> dict:
        with self.ledger.transaction() as db:
            proposal = db.execute(
                "SELECT * FROM proposals WHERE id=?", (key,)
            ).fetchone()
            require(proposal, "missing proposal")
            if proposal["decision"]:
                return json.loads(proposal["decision"])
            plan = json.loads(proposal["plan"])
            active, previous, misses = db.execute(
                "SELECT active,previous,misses FROM selection"
            ).fetchone()
            require(active == encode(plan["before"]), "stale proposal")
            reason, met = compare(plan, rows)
            if reason == "promote":
                previous, active, misses = active, encode(plan["after"]), 0
            else:
                misses += 1
            stop = (
                "budget"
                if remaining <= 0
                else "objectives"
                if met
                else "plateau"
                if misses >= plan["patience"]
                else None
            )
            result = dict(
                id=key,
                reason=reason,
                stop=stop,
                active=json.loads(active),
                evidence=digest(rows),
            )
            db.execute(
                "UPDATE selection SET active=?,previous=?,misses=?",
                (active, previous, misses),
            )
            db.execute(
                "UPDATE proposals SET decision=? WHERE id=?", (encode(result), key)
            )
            return result

    def rollback(self) -> dict:
        with self.ledger.transaction() as db:
            old = db.execute("SELECT previous FROM selection").fetchone()[0]
            require(old, "no rollback state")
            db.execute("UPDATE selection SET active=previous,previous=NULL,misses=0")
            return json.loads(old)


def _assess_pair(pair: dict, reasons: set[str]) -> tuple[str, bool, bool]:
    before, after = pair["before"], pair["after"]
    identity = (
        "family",
        "history",
        "step",
        "target",
        "renderer",
        "checker",
        "judge",
        "review",
    )
    if any(not before.get(k) or before[k] != after.get(k) for k in identity):
        reasons.add("unmatched evidence")
    step = before["step"]
    checks = CHECKS + ("consistency",)
    if step == 2:
        checks += ("preserved", "applied", "focused")
    for row in (before, after):
        if (
            row.get("phase") != "verification"
            or any(row.get(k) is not False for k in ("recorded", "reused", "disputed"))
            or len(row["history"]) != step
            or step not in (1, 2)
            or not row.get("video")
            or len(row.get("frames", [])) < 2
            or not row.get("calls")
            or any(c.get("model") == row.get("judge") for c in row["calls"])
        ):
            reasons.add("ineligible observation")
        if any(type(row["score"].get(k)) is not bool for k in checks):
            reasons.add("missing score")
        if (
            not row.get("checks")
            or any(type(v) is not bool for v in row["checks"])
            or (row["score"].get("correctness") and not all(row["checks"]))
        ):
            reasons.add("unsupported correctness")
    old, new = before["score"], after["score"]
    for k in checks:
        if new.get(k) is not True:
            reasons.add(
                ("regression" if old.get(k) else "failed verification") + " in " + k
            )
    gain = any(
        old.get(k) is False and new.get(k) is True for k in ("correctness", "beginner")
    )
    faster = (
        all(_timed(pair, t) for t in TIMES)
        and all(after[t] <= before[t] for t in TIMES)
        and any(after[t] < before[t] and after[t] * 10 <= before[t] * 9 for t in TIMES)
    )
    return before["family"], gain, faster


def _timed(pair: dict, field: str) -> bool:
    return all(
        type(row.get(field)) in (int, float)
        and isfinite(row[field])
        and row[field] >= 0
        and row["score"].get("generated") is True
        for row in (pair["before"], pair["after"])
    )


def confirm(pairs: list, history: dict, limits: dict) -> dict:
    """Apply the registered rule to fresh submissions, counting a family only once."""
    reasons: set[str] = set()
    observations = set()
    wins: set[str] = set()
    faster: set[str] = set()
    eligible_steps = {(k, i + 1) for k, v in history.items() for i in range(len(v))}
    for pair in pairs:
        family, gain, speed = _assess_pair(pair, reasons)
        step = pair["before"]["step"]
        if (family, step) in observations or history.get(family, [])[:step] != pair[
            "before"
        ]["history"]:
            reasons.add("unregistered or duplicate submission")
        observations.add((family, step))
        if gain:
            wins.add(family)
        if speed:
            faster.add(family)
    if not observations or observations != eligible_steps:
        reasons.add("missing family or step")
    if len(wins if wins else faster) < 2:
        reasons.add("fewer than two distinct wins")
    metrics = {}
    speed_gain = False
    for field, cap in zip(TIMES, ("medianCodeMs", "medianCompletionMs"), strict=True):
        if not pairs or not all(_timed(p, field) for p in pairs):
            reasons.add("missing matched " + field)
            continue
        baseline = median(p["before"][field] for p in pairs)
        selected = sorted(p["after"][field] for p in pairs)
        current = median(selected)
        metrics[field] = dict(before=baseline, after=current)
        if current > baseline * (1 + (limits["maximumSlowdown"] if wins else 0)):
            reasons.add("slowdown in " + field)
        if current > limits[cap]:
            reasons.add("absolute limit in " + field)
        if current < baseline and current <= baseline * (
            1 - limits["speedOnlyReduction"]
        ):
            speed_gain = True
        if field == "completionMs":
            metrics["p95CompletionMs"] = selected[ceil(0.95 * len(selected)) - 1]
            if metrics["p95CompletionMs"] > limits["p95CompletionMs"]:
                reasons.add("p95 limit")
    if not wins and not speed_gain:
        reasons.add("no speed-only gain")
    return dict(
        decision="retain" if reasons else "promote",
        reasons=sorted(reasons),
        qualityWins=sorted(wins),
        speedWins=sorted(faster),
        matched=metrics,
        live=0,
    )
