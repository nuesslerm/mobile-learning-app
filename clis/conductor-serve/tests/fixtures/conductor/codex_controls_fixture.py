"""Verify the settings applied by the Codex composer shortcuts."""

import json


TURNS = [
    {"prompt": "Plan hotkeys.", "model": "gpt-5.6-sol", "effort": "xhigh", "fast": True,
     "mode": "plan", "reply": "Fixture used Plan shortcuts."},
    {"prompt": "Normal hotkeys.", "model": "gpt-5.6-sol", "effort": "xhigh", "fast": False,
     "mode": "default", "reply": "Fixture cleared Plan and Fast."},
]


def configure(agent, *, mapper=False):
    (agent / "loadout-turns.json").write_text(json.dumps([
        {**turn, "verifySandbox": mapper} for turn in TURNS
    ]))


def verify_provider(agent, *, offline=False):
    receipt = agent / "loadout-threads.log"
    threads = receipt.read_text().splitlines() if receipt.is_file() else []
    if (len(threads) != (0 if offline else 2) or (threads and len(set(threads)) != 1)
            or (agent / "claude-user.log").exists()):
        raise ValueError("Unexpected provider activity in the Codex shortcut fixture")
    policies = agent / "shortcut-sandbox.jsonl"
    sandbox = [json.loads(line) for line in policies.read_text().splitlines()] if policies.is_file() else []
    if len(sandbox) != len(threads):
        raise ValueError("Missing Codex shortcut sandbox receipts")
    return {"codexTurns": len(threads), "sandboxPolicies": sandbox}


def verify_capture(rows):
    turns, chats = [], []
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
            turns.append((params.get("prompt", params.get("message")), options["model"], agent["modelReasoningEffort"],
                          options.get("fastMode", agent.get("fastMode", False)), options["permissionMode"]))
            chats.append(params["id"])
    expected = [tuple(turn[key] for key in ("prompt", "model", "effort", "fast", "mode")) for turn in TURNS]
    if turns != expected or len(set(chats)) != 1:
        raise ValueError(f"Unexpected Codex settings frames: {turns}")
    return {"recordedTurns": len(turns)}
