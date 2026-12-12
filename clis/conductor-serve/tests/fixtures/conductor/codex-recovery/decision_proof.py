"""Verify the decisions the disposable Codex scenario sends back to its provider."""
import json

from decision_server import CASES


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def verify_provider(agent, *, offline=False):
    record = agent / "turns.jsonl"
    if offline:
        if record.exists():
            raise ValueError("Offline replay started the Codex provider")
        return {"providerTurns": 0}
    events = rows(record)
    if [event["method"] for event in events] != ["turn/start", "decision"] * len(CASES):
        raise ValueError("The provider did not deliver exactly one decision per turn")
    sessions = {event["thread"] for event in events}
    turns = {event["turn"] for event in events}
    ids = {event["request"] for event in events}
    if len(sessions) != 1 or len(turns) != len(CASES) or len(ids) != len(CASES):
        raise ValueError("The decisions changed conversation or reused an active request")
    for start, reply, case in zip(events[::2], events[1::2], CASES):
        if (start["prompt"] != case[0] or reply["answer"] != case[2]
                or start["turn"] != reply["turn"] or start["request"] != reply["request"]):
            raise ValueError("A decision did not resolve the original request")
    return {"providerTurns": len(CASES), "approvalReplies": 2, "questionReplies": 1}


def verify_wire(cassette, *, active=None, reopened=False):
    pending, queries, decisions = {}, [], []
    for interaction in rows(cassette / "interactions.jsonl"):
        socket = interaction["id"]
        for step in interaction["steps"]:
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "s2c" and payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                if rpc.get("method") in ("toolApproval", "askUserQuestion"):
                    key = (socket, rpc["id"])
                    if key in pending:
                        raise ValueError("A pending decision reused an ID")
                    pending[key] = rpc
            if step["dir"] != "c2s" or payload.get("cmd") != "rpc_to_sidecar":
                continue
            rpc = json.loads(payload["args"]["line"])
            if rpc.get("method") == "query":
                queries.append(rpc["params"])
            if "result" not in rpc or "method" in rpc:
                continue
            request = pending.pop((socket, rpc.get("id")), None)
            if request:
                decisions.append((request, rpc["result"]))
    if reopened:
        if queries or decisions or pending:
            raise ValueError("Reopening replayed a completed decision or started another turn")
        return
    if pending or [query["prompt"] for query in queries] != [case[0] for case in CASES]:
        raise ValueError("The trace did not contain exactly three resolved decisions")
    if len(queries) != len(decisions):
        raise ValueError("The number of decisions did not match the turn count")
    ids = {query["id"] for query in queries}
    ids.update(request["params"]["sessionId"] for request, _ in decisions)
    if len(ids) != 1 or (active is not None and ids != {active}):
        raise ValueError("The decision was presented in a different chat")
    witnessed = [(request["method"], answer) for request, answer in decisions]
    if witnessed != [
        ("toolApproval", {"decision": "allow"}),
        ("toolApproval", {"decision": "deny"}),
        ("askUserQuestion", {"cancelled": False, "answers": ["Fixture choice B"]}),
    ]:
        raise ValueError("A tool approval or question answer changed in transit")
