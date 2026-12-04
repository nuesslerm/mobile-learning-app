"""Verify the synthetic plan's approval and keep its implementation behind the decision."""

import json
import shutil
from pathlib import PurePosixPath

from cassette_fixture import write_cassette


PLAN = "# Verify fixture plan\n\n1. Inspect input.\n2. Verify output."
PROMPT = "Prepare a synthetic review plan."


def verify_provider(agent, *, offline=False):
    log = agent / "plan-inputs.log"
    if offline:
        if log.exists():
            raise ValueError("Offline approval started the provider")
        return
    receipts = [json.loads(line) for line in log.read_text().splitlines()]
    if ([receipt["mode"] for receipt in receipts] != ["plan", "default"]
            or len({receipt["thread"] for receipt in receipts}) != 1):
        raise ValueError("Expected planning and implementation on the original provider thread")


def read_rows(directory):
    return [json.loads(line) for line in (directory / "interactions.jsonl").read_text().splitlines()]


def inspect_wire(rows, *, reopened=False):
    queries, proposals, decisions, implementations = [], [], [], []
    for row_number, row in enumerate(rows):
        for index, step in enumerate(row.get("steps", [])):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") == "query":
                    queries.append(rpc["params"])
                elif isinstance(rpc.get("result"), dict) and "approved" in rpc["result"]:
                    decisions.append((row_number, index, rpc["id"], rpc["result"]))
            elif payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                params = rpc.get("params", {})
                if rpc.get("method") == "exitPlanMode":
                    proposals.append((row_number, index, rpc["id"], params))
                event = params.get("event", {}).get("rawPayload", {}).get("event", {})
                if event.get("type") == "item.completed" and event.get("item", {}).get("text") == "Executed fixture plan.":
                    implementations.append((row_number, index, params["id"]))
    if reopened:
        if queries or proposals or decisions:
            raise ValueError("Restart repeated the plan or approval")
        return
    if not len(queries) == len(proposals) == len(decisions) == len(implementations) == 1:
        raise ValueError("Expected one native query, proposal, decision and implementation")
    query, = queries
    socket, proposal_step, proposal_id, proposal = proposals[0]
    decision_socket, decision_step, decision_id, decision = decisions[0]
    implementation_socket, implementation_step, implementation_chat = implementations[0]
    plan_file = PurePosixPath(decision.get("planFilePath", ""))
    if (proposal["sessionId"] != query["id"] or implementation_chat != query["id"] or query["prompt"] != PROMPT
            or proposal["toolInput"]["plan"] != PLAN or proposal_id != decision_id or decision["approved"] is not True
            or plan_file.parent.parts[-2:] != (".context", "plans") or plan_file.suffix != ".md"
            or not socket == decision_socket == implementation_socket
            or not proposal_step < decision_step < implementation_step):
        raise ValueError("Approval did not implement the original proposal in its chat")
    return socket, decision_step, implementation_step


def verify_wire(directory, *, reopened=False):
    inspect_wire(read_rows(directory), reopened=reopened)


def prepare_replay(source, destination):
    rows = read_rows(source)
    socket, decision, implementation = inspect_wire(rows)
    row = rows[socket]
    for index in range(decision + 1, implementation + 1):
        step = row["steps"][index]
        payload = step.get("payload")
        if step["dir"] == "s2c" and isinstance(payload, dict) and payload.get("event") == "rpc_from_sidecar":
            row["input"].setdefault("pushDependencies", []).append({"step": index, "requestSteps": [decision]})
    shutil.copytree(source, destination)
    write_cassette(destination, rows)
