"""Expected provider delivery for the stock and RCA-backed desktop queue journey."""
from contextlib import closing
import json
import sqlite3


QUEUE_SETTINGS = {
    "default_message_send_mode": "queued",
    "feature_flag_override:queue-messages-disabled": "false",
}


def isolate_queue_scope(database):
    with closing(sqlite3.connect(database)) as db, db:
        db.executemany(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))",
            [("enterprise_data_privacy", "true"), ("auto_rename_new_branches", "false")],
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
