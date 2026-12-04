"""Verify the synthetic plan's approval and keep its implementation behind the decision."""

import json
import shutil
import sqlite3
from contextlib import closing
from pathlib import Path, PurePosixPath
from urllib.parse import unquote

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
    {
        "kind": "token",
        "pattern": r"[.]context%2Fattachments%2F[A-Za-z0-9]{6}%2Fplan[.]md",
        "placeholder": ".context%2Fattachments%2F<plan-folder>%2Fplan.md",
    },
]


def verify_provider(agent, *, offline=False, handoff=False, sent=False, feedback=False):
    log = agent / "plan-inputs.log"
    if offline:
        if log.exists():
            raise ValueError("Offline approval started the provider")
        return
    receipts = [json.loads(line) for line in log.read_text().splitlines()]
    expected = ["plan", "plan"] if feedback else ["plan"] if handoff and not sent else ["plan", "default"]
    thread_count = 2 if sent else 1
    if ([receipt["mode"] for receipt in receipts] != expected
            or len({receipt["thread"] for receipt in receipts}) != thread_count):
        raise ValueError(f"Expected {expected} across {thread_count} provider thread(s)")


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


def prepare_followup_replay(source, destination, *, feedback=False):
    if feedback:
        verify_feedback_wire(source)
    else:
        verify_handoff_wire(source, sent=True)
    rows = read_rows(source)
    for row in rows:
        chats = set()
        trigger = None
        dependencies = []
        for index, step in enumerate(row.get("steps", [])):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") == "query":
                    if chats:
                        trigger = index
                    chats.add(rpc["params"]["id"])
                elif rpc.get("method") == "cancel" or rpc.get("result") == {"approved": False}:
                    trigger = index
            elif trigger is not None and payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                if rpc.get("params", {}).get("id") in chats:
                    dependencies.append({"step": index, "requestSteps": [trigger]})
        if dependencies:
            row["input"].setdefault("pushDependencies", []).extend(dependencies)
    shutil.copytree(source, destination)
    write_cassette(destination, rows)


def verify_feedback_wire(directory, *, reopened=False):
    queries, decisions, proposals, replies = [], [], [], []
    for socket, row in enumerate(read_rows(directory)):
        pending = set()
        for index, step in enumerate(row.get("steps", [])):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") == "query":
                    queries.append((socket, index, rpc["params"]))
                    pending.add(payload["id"])
                elif rpc.get("result") == {"approved": False}:
                    decisions.append((socket, index, rpc["id"]))
                    pending.add(payload["id"])
            elif payload.get("type") == "response" and payload["id"] in pending:
                pending.remove(payload["id"])
                if payload.get("ok") is not True:
                    raise ValueError(f"Plan feedback request failed: {payload.get('error')}")
            elif payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                params = rpc.get("params", {})
                if rpc.get("method") == "exitPlanMode":
                    proposals.append((socket, index, rpc["id"], params))
                event = params.get("event", {}).get("rawPayload", {}).get("event", {})
                if event.get("type") == "item.completed" and event.get("item", {}).get("text") == "Fixture received the plan feedback.":
                    replies.append((socket, index, params["id"]))
        if pending:
            raise ValueError("Missing native feedback acknowledgment")
    if reopened:
        if queries or decisions:
            raise ValueError("Restart repeated the plan feedback")
        restored, = proposals
        if restored[3]["toolInput"]["plan"] != "Fixture received the plan feedback.":
            raise ValueError("Restart restored the wrong plan")
        return restored[2:]
    if len(queries) != 2 or len(proposals) != 2 or not len(decisions) == len(replies) == 1:
        raise ValueError("Expected the original and revised proposals, one decline and one feedback reply")
    (socket, initial_at, initial), (feedback_socket, feedback_at, feedback) = queries
    (proposal_socket, proposal_at, rpc_id, proposal), (revised_socket, revised_at, revised_id, revised) = proposals
    decision_socket, decision_at, decision_id = decisions[0]
    reply_socket, reply_at, reply_chat = replies[0]
    if (not socket == proposal_socket == decision_socket == feedback_socket == reply_socket == revised_socket
            or not initial_at < proposal_at < decision_at < feedback_at < reply_at < revised_at
            or initial["prompt"] != PROMPT or feedback["prompt"] != "Add a rollback check."
            or not initial["id"] == proposal["sessionId"] == feedback["id"] == reply_chat
            or initial["options"]["turnId"] == feedback["options"]["turnId"]
            or proposal["toolInput"]["plan"] != PLAN or rpc_id != decision_id
            or revised["sessionId"] != reply_chat or revised_id == rpc_id
            or revised["toolInput"]["plan"] != "Fixture received the plan feedback."):
        raise ValueError("Feedback did not follow the decline in the original chat")
    return revised_id, revised


def verify_handoff_state(database, worktrees, *, sent=False):
    with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
        workspace, destination = db.execute("SELECT workspace_path, active_session_id FROM workspaces").fetchone()
        chats = db.execute("SELECT id, status FROM sessions WHERE closed_at IS NULL AND NOT is_hidden").fetchall()
        message_chats = {chat for chat, in db.execute("SELECT DISTINCT session_id FROM session_messages")}
    statuses = dict(chats)
    expected_messages = 2 if sent else 1
    if (len(statuses) != 3 or len(message_chats) != expected_messages
            or (destination in message_chats) != sent or not (message_chats | {destination}) <= statuses.keys()
            or set(statuses.values()) != {"idle"}):
        raise ValueError("Handoff did not leave the original plan and the destination in their expected idle chats")
    checkout = Path(workspace).resolve(strict=True)
    if not checkout.is_relative_to(worktrees.resolve()):
        raise ValueError("Plan checkout lies outside the fixture")
    copied_plan, = (checkout / ".context/attachments").glob("*/plan.md")
    if copied_plan.read_text().strip() != PLAN:
        raise ValueError("Handoff changed the plan attachment")


def verify_handoff_wire(directory, *, reopened=False, sent=False):
    queries, cancels, proposals, decisions, copies = [], [], [], [], []
    statuses = []
    actions = []
    for row in read_rows(directory):
        pending = {}
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if payload.get("cmd") == "materialize_local_path_attachment" and payload["args"]["destinationPath"].endswith("/plan.md"):
                path = PurePosixPath(payload["args"]["destinationPath"])
                attachment = PurePosixPath(".context", *path.parts[-3:])
                pending[payload["id"]] = ("copy", attachment)
            elif payload.get("type") == "response" and payload["id"] in pending:
                operation, detail = pending.pop(payload["id"])
                if payload.get("ok") is not True:
                    raise ValueError(f"Handoff {operation} failed")
                if operation == "copy":
                    if payload.get("result") != {"kind": "written"}:
                        raise ValueError("Handoff did not write the plan attachment")
                    copies.append(detail)
                    actions.append("copy")
                elif operation == "status":
                    statuses.append(detail)
            elif payload.get("cmd") == "plugin:sql|execute" and payload["args"]["query"] == "UPDATE sessions SET status = ? WHERE id = ?":
                pending[payload["id"]] = ("status", payload["args"]["values"])
            elif payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") == "query":
                    queries.append(rpc["params"])
                    pending[payload["id"]] = ("query", None)
                    actions.append("query")
                elif rpc.get("method") == "cancel":
                    cancels.append(rpc["params"])
                    pending[payload["id"]] = ("cancel", None)
                    actions.append("cancel")
                elif rpc.get("result") == {"approved": False}:
                    decisions.append(rpc["id"])
                    pending[payload["id"]] = ("decision", None)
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
    if (len(queries) != (2 if sent else 1) or not len(cancels) == len(proposals) == len(decisions) == len(copies) == 1):
        raise ValueError("Expected the original planning turn and one handoff decision, cancel and copy")
    query = queries[0]
    cancel, = cancels
    proposal_id, proposal = proposals[0]
    if (proposal["sessionId"] != query["id"] or cancel["id"] != query["id"]
            or cancel["turnId"] != query["options"]["turnId"] or query["prompt"] != PROMPT
            or proposal["toolInput"]["plan"] != PLAN or decisions != [proposal_id]):
        raise ValueError("Handoff changed the source plan, chat or turn")
    source_statuses = [status for status, chat in statuses if chat == query["id"]]
    if "needs_plan_response" not in source_statuses or source_statuses[-2:] != ["cancelling", "idle"]:
        raise ValueError("Handoff did not clear the source chat's pending status")
    if sent:
        destination = queries[1]
        expected = f"@⟦plan.md⟧({copies[0]})Read the handed-off plan."
        if (actions[-1] != "query" or destination["id"] == query["id"]
                or unquote(destination["prompt"]) != expected):
            raise ValueError("Send did not deliver the copied handoff to a distinct destination chat")
