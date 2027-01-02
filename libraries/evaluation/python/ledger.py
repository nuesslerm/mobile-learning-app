"""One private SQLite ledger for the entire Reader study, including resumed work."""

import json
import os
from pathlib import Path
import sqlite3
import time
from contextlib import contextmanager
from collections.abc import Iterator
from libraries.evaluation.python.plan import digest, encode, require

BUDGET = {"architecture": 20, "tuning": 12, "visual-review": 9, "verification": 19}

LIMITS = {
    **BUDGET,
    "exploration": 60,
    "routine": 12,
    "teaching": 12,
    "refinement": 6,
    "diagram": 3,
    "rerender": 1,
    "investigation": 12,
    "design": 6,
    "design-layout": 2,
}


def fingerprint(
    stage: dict, history: list, parents: dict, repetition: int, runtime: dict
) -> str:
    upstream = {k: [v["key"], v["outputHash"]] for k, v in parents.items()}
    return digest([stage, history, upstream, repetition, runtime])


def available(windows: list, reserve: int) -> str:
    known = True
    for window in windows:
        remaining = window.get("remaining")
        projected = window.get("projected")
        if type(remaining) not in (int, float) or not 0 <= remaining <= 100:
            known = False
            continue
        if remaining <= reserve:
            return "reserve"
        if type(projected) not in (int, float) or not 0 <= projected <= 100:
            known = False
        elif remaining - projected < reserve:
            return "reserve"
    return "measured" if windows and known else "quota unknown"


class Ledger:
    def __init__(self, path: Path) -> None:
        path.mkdir(mode=0o700, parents=True, exist_ok=True)
        require(
            not path.is_symlink() and not path.stat().st_mode & 0o077,
            "ledger requires private directory",
        )
        self.path = path
        with self.transaction() as db:
            db.execute(
                "CREATE TABLE IF NOT EXISTS limits(phase TEXT PRIMARY KEY, cap INTEGER, reserves TEXT)"
            )
            db.execute("""CREATE TABLE IF NOT EXISTS calls(
              key TEXT PRIMARY KEY, phase TEXT NOT NULL, sub TEXT NOT NULL, owner INTEGER NOT NULL,
              started INTEGER, ended INTEGER, state TEXT NOT NULL, meta TEXT, quota TEXT, receipt TEXT,
              projected INTEGER, used INTEGER, output_hash TEXT, outcome TEXT)""")

    @contextmanager
    def transaction(self) -> Iterator[sqlite3.Connection]:
        db = sqlite3.connect(self.path / "study.sqlite", timeout=10)
        db.row_factory = sqlite3.Row
        try:
            with db:
                db.execute("BEGIN IMMEDIATE")
                yield db
        finally:
            db.close()

    def admit(
        self,
        phase: str,
        key: str,
        stage: dict,
        cap: int,
        reserves: dict,
        windows: list,
        projected: int,
        meta: dict,
    ) -> dict:
        require(
            len(key) == 64 and all(c in "0123456789abcdef" for c in key), "invalid key"
        )
        sub = stage["subscription"]
        require(
            0 < cap <= LIMITS[phase]
            and (
                sub in ("claude", "codex")
                or (phase == "verification" and sub == "opencode")
            ),
            "invalid budget",
        )
        if phase == "verification":
            reserves = dict(reserves, opencode=40)
        with self.transaction() as db:
            for policy_row in db.execute("SELECT phase FROM limits"):
                require(
                    (policy_row["phase"] in BUDGET) == (phase in BUDGET),
                    "separate decision and exploration ledgers",
                )
            db.execute(
                "INSERT OR IGNORE INTO limits VALUES(?,?,?)",
                (phase, cap, encode(reserves)),
            )
            policy = db.execute(
                "SELECT * FROM limits WHERE phase=?", (phase,)
            ).fetchone()
            limit = min(cap, policy["cap"])
            reserve = max(reserves[sub], json.loads(policy["reserves"])[sub])
            for row in db.execute(
                "SELECT key,owner FROM calls WHERE state='running'"
            ).fetchall():
                try:
                    os.kill(row["owner"], 0)
                except ProcessLookupError:
                    db.execute(
                        "UPDATE calls SET state='interrupted',ended=? WHERE key=?",
                        (time.time_ns(), row["key"]),
                    )
            prior = db.execute("SELECT * FROM calls WHERE key=?", (key,)).fetchone()
            if prior:
                if prior["state"] != "complete":
                    return dict(status=prior["state"], key=key)
                data = json.loads((self.path / (key + ".json")).read_bytes())
                require(digest(data) == prior["output_hash"], "saved output changed")
                return dict(
                    status="complete",
                    key=key,
                    reused=True,
                    outputHash=prior["output_hash"],
                    text=data["text"],
                    verdict=data["verdict"],
                    receipt=prior["receipt"],
                )
            if (
                db.execute(
                    "SELECT count(*) FROM calls WHERE phase=?", (phase,)
                ).fetchone()[0]
                >= limit
            ):
                return dict(status="cap")
            quota = available(windows, reserve)
            if quota == "reserve":
                return dict(status=quota)
            if (
                sub != "opencode"
                and db.execute(
                    "SELECT 1 FROM calls WHERE sub=? AND state='running'", (sub,)
                ).fetchone()
            ):
                return dict(status="busy")
            db.execute(
                """INSERT INTO calls(key,phase,sub,owner,started,state,meta,quota,projected)
                       VALUES(?,?,?,?,?,'running',?,?,?)""",
                (
                    key,
                    phase,
                    sub,
                    os.getpid(),
                    time.time_ns(),
                    encode(dict(meta, stage=stage)),
                    encode(dict(status=quota, windows=windows, reserve=reserve)),
                    projected,
                ),
            )
            return dict(status="admitted", key=key, quota=quota)

    def finish(self, key: str, result: dict) -> dict:
        with self.transaction() as db:
            row = db.execute(
                "SELECT state,owner FROM calls WHERE key=?", (key,)
            ).fetchone()
            require(
                row and row["state"] == "running" and row["owner"] == os.getpid(),
                "no owned admission",
            )
            state = result["status"]
            require(
                state in ("complete", "failed", "cancelled", "interrupted"),
                "invalid terminal state",
            )
            path = self.path / (key + ".json")
            with path.open("x") as f:
                f.write(encode(result))
                f.flush()
                os.fsync(f.fileno())
            db.execute(
                """UPDATE calls SET ended=?,state=?,receipt=?,used=?,output_hash=?,outcome=? WHERE key=?""",
                (
                    time.time_ns(),
                    state,
                    result.get("receipt"),
                    result.get("tokens"),
                    digest(result),
                    result.get("verdict"),
                    key,
                ),
            )
        return dict(result, key=key, outputHash=digest(result), reused=False)

    def summary(self, phase: str) -> list:
        with self.transaction() as db:
            return [
                dict(row)
                for row in db.execute(
                    """SELECT sub,count(*) calls,
                    sum(projected) estimatedTokens, sum(used) reportedTokens,count(used) measured,
                    sum(state='complete') completed,sum(state='running') running,sum(state='interrupted') interrupted,
                    sum(json_extract(quota,'$.status')='quota unknown') unknownQuota
                    FROM calls WHERE phase=? GROUP BY sub ORDER BY sub""",
                    (phase,),
                )
            ]
