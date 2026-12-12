"""Verify the recorded Claude usage journey."""

import json

PROMPT = "Send to the selected Claude fixture."


def verify_usage_capture(rows):
    tabs, changes, models = [], [], []
    for row in rows:
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] != "c2s" or payload.get("type") != "invoke":
                continue
            command, args = payload["cmd"], payload["args"]
            if command == "plugin:sql|execute":
                query, values = args["query"], args["values"]
                if query.startswith("INSERT INTO sessions"):
                    tabs.append((values[0], values[2], values[3]))
                if query.startswith("UPDATE sessions SET agent_type = ?, model = ?"):
                    changes.append((values[-1], values[0], values[1]))
            if command == "rpc_to_sidecar":
                params = json.loads(args["line"]).get("params", {})
                if params.get("type") == "query" and PROMPT in (params.get("prompt") or ""):
                    models.append(params["options"]["model"])
    expected = [("codex", "gpt-5.6-sol"), ("codex", "gpt-5.6-sol"), ("claude", "sonnet-4-6")]
    if [(agent, model) for _, agent, model in tabs] != expected or len({tab[0] for tab in tabs}) != 3:
        raise ValueError("Expected two original Codex tabs and one new Sonnet tab")
    if changes != [(tabs[0][0], "claude", "sonnet-4-6")] or models != ["sonnet-4-6"]:
        raise ValueError("Expected an in-place empty tab switch and one Sonnet query")


def verify_usage_turns(agent, mode):
    counts = {}
    for provider, file, expected in (
        ("codex", "turns.log", "turn/start"),
        ("claude", "claude-user.log", "sonnet-4-6"),
    ):
        log = agent / file
        turns = log.read_text().splitlines() if log.is_file() else []
        if turns != ([expected] if mode == "reference" else []):
            raise ValueError(f"Unexpected {provider} turns in {mode}")
        counts[f"{provider}Turns"] = len(turns)
    return counts
