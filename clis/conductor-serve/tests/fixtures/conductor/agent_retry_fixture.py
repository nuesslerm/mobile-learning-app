"""Check Retry delivery on a disposable Conductor connection and provider thread."""

import json

from claude_retry_fixture import PROMPT as CLAUDE_PROMPT, verify_delivery as verify_claude


MODES = ("claude", "codex", "new-chat")
PROVIDER_TURNS = 2
CODEX_PROMPT = "Retry this synthetic Codex turn."


def prompts(mode):
    if mode == "claude":
        return [CLAUDE_PROMPT, CLAUDE_PROMPT]
    if mode == "new-chat":
        return ["Warm up this Codex chat.", CODEX_PROMPT]
    return [CODEX_PROMPT, CODEX_PROMPT]


def verify_provider(agent, mode, *, offline=False, mapped=False):
    log = agent / ("claude-recovery.jsonl" if mode == "claude" else "turns.jsonl")
    if offline:
        if log.exists():
            raise ValueError("Offline Retry started the provider")
        return
    if mode == "claude":
        return verify_claude(agent, mapped=mapped)
    turns = [json.loads(line) for line in log.read_text().splitlines()]
    outcomes = ["completed", "failed"] if mode == "new-chat" else ["failed", "completed"]
    if ([row["method"] for row in turns] != ["turn/start"] * 2
            or [row["prompt"] for row in turns] != prompts(mode)
            or [row["outcome"] for row in turns] != outcomes
            or len({row["thread"] for row in turns}) != 1 or len({row["turn"] for row in turns}) != 2):
        raise ValueError("Retry changed the provider thread, turn sequence or message")


def verify_wire(cassette, mode, *, active=None, reopened=False):
    calls, failures, materialized = [], [], []
    claude_failed_chat = None
    claude_can_retry = False
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        pending = set()
        for step in json.loads(line)["steps"]:
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s":
                if payload.get("cmd") == "rpc_to_sidecar":
                    rpc = json.loads(payload["args"]["line"])
                    if rpc.get("method") in ("query", "steer", "cancel"):
                        if mode == "claude" and calls and not claude_can_retry:
                            raise ValueError("Claude Retry was dispatched before the failed turn settled")
                        calls.append(rpc)
                if (payload.get("cmd") == "materialize_local_path_attachment"
                        and payload["args"]["destinationPath"].endswith("/Transcript of Codex.md")):
                    pending.add(payload["id"])
            elif step["dir"] == "s2c":
                if payload.get("type") == "response" and payload["id"] in pending:
                    pending.remove(payload["id"])
                    materialized.append(payload.get("ok") is True and payload.get("result", {}).get("kind") == "written")
                if payload.get("event") == "rpc_from_sidecar":
                    rpc = json.loads(payload["payload"]["line"])
                    raw = rpc.get("params", {}).get("event", {}).get("rawPayload", {})
                    if mode == "claude" and raw.get("type") == "result" and raw.get("is_error"):
                        failures.append(raw.get("result"))
                        claude_failed_chat = rpc["params"]["id"]
                    elif (claude_failed_chat and rpc.get("method") == "sessionStatusNotification"
                          and rpc["params"]["id"] == claude_failed_chat
                          and rpc["params"].get("status") == "idle"):
                        claude_can_retry = True
                    elif mode != "claude" and raw.get("event", {}).get("type") == "turn.failed":
                        error = raw["event"]["error"]
                        failures.append((error.get("message"), error.get("codexErrorInfo")))
        if pending:
            raise ValueError("The Retry transcript materialization never returned")
    if reopened:
        if calls:
            raise ValueError("Reopening the Retry outcome dispatched another message")
        return
    if [rpc["method"] for rpc in calls] != ["query", "query"]:
        raise ValueError("Retry should record exactly two native queries")
    first, second = (rpc["params"] for rpc in calls)
    if ([first["prompt"], second["prompt"]] != prompts(mode)
            or first["id"] != second["id"] or (active is not None and first["id"] != active)
            or first["options"]["turnId"] == second["options"]["turnId"]):
        raise ValueError("Retry did not keep the original chat and use a distinct turn")
    expected_failure = "Fixture Claude turn failed." if mode == "claude" else ("Fixture Codex turn failed.", "other")
    if failures != [expected_failure]:
        raise ValueError(f"Retry changed the native failure details: {failures}")
    if mode == "new-chat" and materialized != [True]:
        raise ValueError("Retry in new chat must materialize exactly one transcript attachment")
