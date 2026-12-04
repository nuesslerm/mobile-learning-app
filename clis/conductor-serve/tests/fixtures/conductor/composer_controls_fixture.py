"""Verify the native effects of the composer controls journey."""

import json
import re
import sqlite3
from contextlib import closing
from pathlib import Path

from discovery_checkpoints import ConductorState


HERE = Path(__file__).resolve().parent


def verify_capture(rows):
    writes = []
    for row in rows:
        pending = {}
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "plugin:sql|execute":
                args = payload["args"]
                match = re.fullmatch(r"UPDATE sessions SET (.+) WHERE id = \?", args["query"], re.S)
                if match is not None:
                    assignments = [part.strip() for part in match[1].split(",")]
                    if "fast_mode = ?" in assignments:
                        values = args["values"]
                        pending[step["rid"]] = (values[-1], values[assignments.index("fast_mode = ?")])
            if step["dir"] == "s2c" and payload.get("type") == "response" and payload.get("ok") is True:
                if step.get("rid") in pending:
                    writes.append(pending.pop(step["rid"]))
    if [value for _, value in writes] != [1, 0] or len({chat for chat, _ in writes}) != 1:
        raise ValueError(f"Expected two acknowledged Fast changes to the same chat, got {len(writes)}")
    verify_unshared_draft(rows)
    return {"fastWrites": 2, "draftOnWire": False}


def verify_unshared_draft(rows):
    wire = json.dumps(rows)
    if any(fragment in wire for fragment in ("Unsent first line.", "Unsent second line.")):
        raise ValueError("The unsent draft entered the native cassette")


def verify_idle(agent, database=None):
    if any((agent / name).exists() for name in ("turns.log", "turns.jsonl", "claude-user.log")):
        raise ValueError("The composer controls journey started a provider turn")
    if database:
        with closing(sqlite3.connect(database)) as db:
            assert db.execute("SELECT COUNT(*) FROM session_messages").fetchone() == (0,)
            assert db.execute("SELECT fast_mode FROM sessions").fetchall() == [(0,), (0,)]
    return {"providerTurns": 0}


def seed_draft_workspace(state):
    identities = iter(f"00000000-0000-4000-8000-00000000040{index}" for index in range(3))
    ConductorState.restore(state, {"openChats": "2", "closedChats": "0", "activeIndex": "1"}, make_id=identities.__next__)
    with closing(sqlite3.connect(state.database)) as db:
        path, branch = db.execute("SELECT workspace_path, branch FROM workspaces").fetchone()
    return Path(path), branch


def seeded_identity_reads(database):
    with closing(sqlite3.connect(database)) as db:
        rows = db.execute("SELECT id FROM repos UNION SELECT local_id FROM workspaces UNION SELECT id FROM sessions")
        identities = [value for value, in rows]
    script = (HERE / "seeded-chat-reads.js").read_text()
    return script.replace("__IDENTITIES__", json.dumps(identities))
