"""Verify provider activity and native MCP status replies."""

import json


MODES = ("empty", "configured", "error")


def verify_provider(provider_log, checks):
    methods = [json.loads(line)["method"] for line in provider_log.read_text().splitlines()] if provider_log.exists() else []
    if methods != ["mcpServerStatus/list"] * checks:
        raise ValueError(f"Expected {checks} MCP status requests and no provider turns")


def verify_status(cassette, provider_log, mode, *, offline=False):
    verify_provider(provider_log, 0 if offline else 2)
    return {**verify_cassette(cassette, mode), "providerTurns": 0}


def verify_cassette(cassette, mode):
    refresh_requests = []
    outcomes = []
    with (cassette / "interactions.jsonl").open() as interactions:
        for line in interactions:
            pending = set()
            for step in json.loads(line).get("steps", []):
                payload = step.get("payload")
                if not isinstance(payload, dict):
                    continue
                if payload.get("cmd") == "rpc_to_sidecar":
                    request = json.loads(payload["args"]["line"])
                    if request.get("method") == "fetchAvailableMCP":
                        pending.add(request["id"])
                        refresh_requests.append(request["params"].get("forceRefresh", False))
                elif payload.get("event") == "rpc_from_sidecar":
                    reply = json.loads(payload["payload"]["line"])
                    if reply.get("id") in pending and "method" not in reply:
                        pending.remove(reply["id"])
                        agent = reply["result"]["agent"]
                        if agent["agentType"] != "codex":
                            raise ValueError("MCP status reply came from another provider")
                        outcomes.append(agent)
            if pending:
                raise ValueError("Mimic missed a terminal MCP status reply")
    if refresh_requests != [False, True] or len(outcomes) != 2:
        raise ValueError("Expected an initial MCP status request followed by a forced refresh")

    expected_server = {"name": "fixture-status", "status": "connected", "tools": [{"name": "ping"}]}
    if mode in ("empty", "configured"):
        servers = [expected_server] if mode == "configured" else []
        valid = all(agent.get("mcpServers") == servers for agent in outcomes)
    else:
        valid = all("Fixture MCP discovery failed" in agent.get("error", "") for agent in outcomes)
    if not valid:
        raise ValueError(f"Recorded MCP replies did not match the {mode} fixture")
    return {"status": mode, "requests": len(refresh_requests), "replies": len(outcomes)}
