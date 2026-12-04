"""Verify the synthetic plan's approval and keep its implementation behind the decision."""

import json
import shutil
import sqlite3
from contextlib import closing
from pathlib import Path, PurePosixPath

from cassette_fixture import write_cassette


PLAN = "# Verify fixture plan\n\n1. Inspect input.\n2. Verify output."
PROMPT = "Prepare a synthetic review plan."


HANDOFF_PATH_RULES = [
    {
        "kind": "token",
        "pattern": r"draft-attachments/(<uuid:[0-9]+>|[a-f0-9-]{36})/[A-Za-z0-9]{6}/plan[.]md",
        "placeholder": "draft-attachments/$1/<plan-folder>/plan.md",
    },
    {
        "kind": "token",
        "pattern": r"[.]context/attachments/[A-Za-z0-9]{6}/plan[.]md",
        "placeholder": ".context/attachments/<plan-folder>/plan.md",
    },
]


def verify_provider(agent, *, offline=False, handoff=False):
    log = agent / "plan-inputs.log"
    if offline:
        if log.exists():
            raise ValueError("Offline approval started the provider")
        return
    receipts = [json.loads(line) for line in log.read_text().splitlines()]
    expected = ["plan"] if handoff else ["plan", "default"]
    if ([receipt["mode"] for receipt in receipts] != expected
            or len({receipt["thread"] for receipt in receipts}) != 1):
        raise ValueError(f"Expected {expected} on the original provider thread")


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


def verify_handoff_draft(database, worktrees):
    with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
        workspace, destination = db.execute("SELECT workspace_path, active_session_id FROM workspaces").fetchone()
        chats = db.execute("SELECT id, status FROM sessions WHERE closed_at IS NULL AND NOT is_hidden").fetchall()
        source, = (chat for chat, in db.execute("SELECT DISTINCT session_id FROM session_messages"))
    statuses = dict(chats)
    if (len(statuses) != 3 or source == destination or not {source, destination} <= statuses.keys()
            or set(statuses.values()) != {"idle"}):
        raise ValueError("Handoff did not leave the original plan and the unsent destination in idle chats")
    checkout = Path(workspace).resolve(strict=True)
    if not checkout.is_relative_to(worktrees.resolve()):
        raise ValueError("Plan checkout lies outside the fixture")
    copied_plan, = (checkout / ".context/attachments").glob("*/plan.md")
    if copied_plan.read_text().strip() != PLAN:
        raise ValueError("Handoff changed the plan attachment")


def verify_handoff_wire(directory, *, reopened=False):
    queries, cancels, proposals, decisions, copies = [], [], [], [], []
    statuses = []
    for row in read_rows(directory):
        pending = {}
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if payload.get("cmd") == "materialize_local_path_attachment" and payload["args"]["destinationPath"].endswith("/plan.md"):
                pending[payload["id"]] = "copy"
            elif payload.get("type") == "response" and payload["id"] in pending:
                operation = pending.pop(payload["id"])
                if payload.get("ok") is not True:
                    raise ValueError(f"Handoff {operation} failed")
                if operation == "copy":
                    copies.append(payload.get("result") == {"kind": "written"})
                elif isinstance(operation, tuple):
                    statuses.append(operation)
            elif payload.get("cmd") == "plugin:sql|execute" and payload["args"]["query"] == "UPDATE sessions SET status = ? WHERE id = ?":
                pending[payload["id"]] = tuple(payload["args"]["values"])
            elif payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") == "query":
                    queries.append(rpc["params"])
                    pending[payload["id"]] = "query"
                elif rpc.get("method") == "cancel":
                    cancels.append(rpc["params"])
                    pending[payload["id"]] = "cancel"
                elif rpc.get("result") == {"approved": False}:
                    decisions.append(rpc["id"])
                    pending[payload["id"]] = "decision"
            elif payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                if rpc.get("method") == "exitPlanMode":
                    proposals.append((rpc["id"], rpc["params"]))
        if pending:
            raise ValueError("Missing handoff reply")
    if reopened:
        if queries or cancels or proposals or decisions or copies:
            raise ValueError("Restart repeated the handoff or provider dispatch")
        return
    if not len(queries) == len(cancels) == len(proposals) == len(decisions) == 1 or copies != [True]:
        raise ValueError("Expected planning, one handoff decision, one cancel and one copied draft")
    query, = queries
    cancel, = cancels
    proposal_id, proposal = proposals[0]
    if (proposal["sessionId"] != query["id"] or cancel["id"] != query["id"]
            or cancel["turnId"] != query["options"]["turnId"] or query["prompt"] != PROMPT
            or proposal["toolInput"]["plan"] != PLAN or decisions != [proposal_id]):
        raise ValueError("Handoff changed the source plan, chat or turn")
    source_statuses = [status for status, chat in statuses if chat == query["id"]]
    if "needs_plan_response" not in source_statuses or source_statuses[-2:] != ["cancelling", "idle"]:
        raise ValueError("Handoff did not clear the source chat's pending status")
