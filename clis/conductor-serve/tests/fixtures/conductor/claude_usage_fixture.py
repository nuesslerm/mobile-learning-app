"""Verify and replay the synthetic organization and Claude usage journey."""

import json
import shutil

from cassette_fixture import write_cassette
from model_fixture import organization_cache

ACCOUNT_ALIAS = "/fixture/account"
PROMPT = "Send to the selected Claude fixture."


def prepare_usage_replay(source, destination, synthetic_token):
    rows = [json.loads(line) for line in (source / "interactions.jsonl").read_text().splitlines()]
    tabs, changes, models = [], [], []
    restored = 0
    for row in rows:
        reads = set()
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "s2c" and step.get("rid") in reads:
                if not str(payload.get("result")).startswith("fx-conductor-keychain-"):
                    raise ValueError("Expected a redacted organization cache")
                payload["result"] = organization_cache(synthetic_token, ACCOUNT_ALIAS)
                restored += 1
            if step["dir"] != "c2s" or payload.get("type") != "invoke":
                continue
            command, args = payload["cmd"], payload["args"]
            if command == "get_keychain_setting" and args["key"] == "cached_organizations_2":
                reads.add(step["rid"])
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
    if restored != 1:
        raise ValueError("Expected one redacted organization cache response")
    shutil.copytree(source, destination)
    write_cassette(destination, rows)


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
