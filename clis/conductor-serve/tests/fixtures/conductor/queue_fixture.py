"""Expected provider delivery for the stock and RCA-backed desktop queue journey."""
from contextlib import closing
import json
import sqlite3


QUEUE_SETTINGS = {
    "default_message_send_mode": "queued",
    "feature_flag_override:queue-messages-disabled": "false",
}


STEERING_MODES = ("direct", "queued", "edit")


def isolate_queue_scope(database, *, steering=None):
    with closing(sqlite3.connect(database)) as db, db:
        db.executemany(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))",
            [("enterprise_data_privacy", "true"), ("auto_rename_new_branches", "false"),
             *([("default_message_send_mode", "steering")] if steering == "direct" else [])],
        )


def verify_queue_delivery(log):
    turns = [json.loads(line) for line in log.read_text().splitlines()]
    if [row["method"] for row in turns] != ["turn/start", "turn/interrupt", "turn/start"]:
        raise RuntimeError("Expected one interrupt and one queued dispatch")
    held, stopped, resumed = turns
    if (held["thread"] != stopped["thread"] or stopped["thread"] != resumed["thread"]
            or held["turn"] != stopped["turn"] or held["turn"] == resumed["turn"]
            or held["prompt"] != "Start held turn." or resumed["prompt"] != "Resume this queued message."):
        raise RuntimeError("Queue delivery changed the prompt, turn, or thread identity")


def verify_queue_scope(cassette, *, active=None, reopened=False):
    corpus = (cassette / "interactions.jsonl").read_text()
    if "This draft belongs to the other chat." in corpus:
        raise ValueError("The sibling draft appeared on the native wire")
    calls = []
    for line in corpus.splitlines():
        for step in json.loads(line)["steps"]:
            if step["dir"] != "c2s" or step.get("kind") != "json":
                continue
            payload = step["payload"]
            if payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") in ("query", "cancel", "steer"):
                    calls.append(rpc)
    expected = [] if reopened else ["query", "cancel", "query"]
    if [rpc["method"] for rpc in calls] != expected:
        raise ValueError("Unexpected native dispatch sequence in the two-tab queue")
    if not reopened:
        held, stopped, resumed = (rpc["params"] for rpc in calls)
        chat = active or held["id"]
        if ([held["id"], stopped["id"], resumed["id"]] != [chat] * 3
                or held["options"]["turnId"] != stopped["turnId"]
                or resumed["options"]["turnId"] == stopped["turnId"]
                or held["prompt"] != "Start held turn." or resumed["prompt"] != "Resume this queued message."):
            raise ValueError("The queue wire changed the prompt, chat or turn identity")


def steering_prompt(mode):
    return "Steer this fixture. Revised." if mode == "edit" else "Steer this fixture."


def verify_steering_provider(agent, mode, *, offline=False):
    log = agent / "turns.jsonl"
    turns = [json.loads(line) for line in log.read_text().splitlines()] if log.is_file() else []
    if offline:
        if turns:
            raise ValueError("Offline steering started the provider")
        return
    if [row["method"] for row in turns] != ["turn/start", "turn/steer"]:
        raise ValueError("Expected one provider turn and one steer")
    start, steer = turns
    if (start["thread"] != steer["thread"] or start["turn"] != steer["turn"]
            or start["prompt"] != "Start held turn." or steer["prompt"] != steering_prompt(mode)):
        raise ValueError("Steering changed the provider thread, turn or prompt")


def verify_steering_capture(cassette, mode, *, active=None, reopened=False):
    corpus = (cassette / "interactions.jsonl").read_text()
    if "This draft stays unsent." in corpus:
        raise ValueError("An unsent draft entered the steering cassette")
    calls, acknowledgments, writes = [], [], []
    for line in corpus.splitlines():
        for step in json.loads(line)["steps"]:
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s":
                args = payload.get("args", {})
                if payload.get("cmd") == "rpc_to_sidecar":
                    rpc = json.loads(args["line"])
                    if rpc.get("method") in ("query", "steer", "cancel"):
                        calls.append(rpc)
                if payload.get("cmd") == "plugin:sql|execute":
                    writes.append((args["query"], args["values"]))
            if step["dir"] == "s2c" and payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                if "result" in rpc and "method" not in rpc:
                    acknowledgments.append((rpc["id"], rpc["result"]))
    expected = [] if reopened else ["query", "steer"]
    if [rpc["method"] for rpc in calls] != expected:
        raise ValueError("Unexpected renderer dispatch during steering")
    if not reopened:
        if [result for rpc_id, result in acknowledgments if rpc_id == calls[1]["id"]] != [{}]:
            raise ValueError("The native steer needs one sidecar acknowledgment")
        start, steer = (rpc["params"] for rpc in calls)
        chat = active or start["id"]
        if ([start["id"], steer["id"]] != [chat] * 2 or start["prompt"] != "Start held turn."
                or steer["prompt"] != steering_prompt(mode)):
            raise ValueError("Steering changed the renderer chat or prompt")
        if mode != "direct":
            verify_steering_outbox(writes, steer, mode)


def verify_steering_outbox(writes, steer, mode):
    inserted = {json.loads(values[2])["message"]: values[0] for query, values in writes
                if query.startswith("INSERT OR IGNORE INTO session_messages_outbox (")}
    edited = {values[-1]: json.loads(values[0])["message"] for query, values in writes
              if query.startswith("UPDATE session_messages_outbox SET delivery_payload")}
    changed = [values[1] for query, values in writes
               if query.startswith("UPDATE session_messages_outbox SET mode =") and values[0] == "steer"]
    deleted = [values[0] for query, values in writes
               if query == "DELETE FROM session_messages_outbox WHERE message_id = ?"]
    message = steer["options"]["userMessageId"]
    if inserted.get("Steer this fixture.") != message or changed != [message] or deleted.count(message) != 1:
        raise ValueError("Steer must change and clear the original queued message")
    if mode == "edit":
        discarded = inserted.get("Discard this queued draft.")
        if (discarded is None or edited.get(discarded) != "Discard this queued draft. Revised."
                or deleted.count(discarded) != 1 or edited.get(message) != steering_prompt(mode)):
            raise ValueError("Queue edits must preserve both original outbox IDs")
