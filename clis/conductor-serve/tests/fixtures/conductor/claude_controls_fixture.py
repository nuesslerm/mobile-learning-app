"""Verify Plan and Fast behavior in two disposable Claude chats."""

import json

FAVORITES = [("codex", "gpt-5.6-sol"), ("claude", "sonnet-4-6"), ("claude", "opus-5-5-1m")]
TURNS = [
    ("Plan first.", "sonnet-4-6", "plan", False),
    ("Default next.", "sonnet-4-6", "default", False),
    ("Fast first.", "opus-5-5-1m", "default", True),
    ("Normal next.", "opus-5-5-1m", "default", False),
]


def configure(agent):
    (agent / "claude-controls.json").write_text(json.dumps(TURNS))


def verify_provider(agent, *, offline=False, require_model=False):
    log = agent / "claude-controls-turns.jsonl"
    rows = [json.loads(line) for line in log.read_text().splitlines()] if log.is_file() else []
    actual = [tuple(row[key] for key in ("prompt", "model", "mode", "fast")) for row in rows]
    if offline:
        if actual:
            raise ValueError("Offline replay started the Claude fixture")
    elif actual != TURNS or rows[0]["session"] != rows[1]["session"] or any(
        row["session"] == rows[0]["session"] for row in rows[2:]
    ):
        raise ValueError(f"Unexpected Claude controls receipts: {rows}")
    if (agent / "turns.log").exists():
        raise ValueError("The Claude controls journey started a Codex turn")
    if require_model and any(not row["observedModel"] for row in rows):
        raise ValueError("The RCA executor did not set a model on the Claude fixture")
    if require_model and rows[2]["session"] != rows[3]["session"]:
        raise ValueError("The RCA executor did not resume the Opus provider session")
    return {"claudeTurns": len(rows), "providerSessions": len({row["session"] for row in rows})}


def verify_capture(rows):
    actual, chats = [], []
    for row in rows:
        for step in row.get("steps", []):
            payload = step.get("payload")
            if step["dir"] != "c2s" or not isinstance(payload, dict) or payload.get("cmd") != "rpc_to_sidecar":
                continue
            rpc = json.loads(payload["args"]["line"])
            if rpc.get("method") != "query":
                continue
            params = rpc["params"]
            options = params["options"]
            agent = options.get("agentParams", {})
            fast = options.get("fastMode")
            if not isinstance(fast, bool):
                fast = agent.get("fastMode", False)
            actual.append((params.get("prompt", params.get("message", "")).splitlines()[-1], options["model"],
                           options.get("permissionMode", "default"), fast))
            chats.append(params["id"])
    if actual != TURNS or len(set(chats)) != 2 or chats[0] != chats[1] or chats[2] != chats[3]:
        raise ValueError(f"Unexpected Claude controls frames: {actual}")
    return {"recordedTurns": len(actual)}
