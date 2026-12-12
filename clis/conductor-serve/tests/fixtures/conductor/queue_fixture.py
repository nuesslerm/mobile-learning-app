"""Expected provider delivery for the stock and RCA-backed desktop queue journey."""
from contextlib import closing
import json
import shutil
import sqlite3

from cassette_fixture import write_cassette


QUEUE_SETTINGS = {
    "default_message_send_mode": "queued",
    "feature_flag_override:queue-messages-disabled": "false",
}


STEERING_KEYS = ("keyboard", "keyboard-edit")
STEERING_MODES = ("direct", "queued", "edit", *STEERING_KEYS)
QUEUE_DELIVERY_PROMPTS = ("Start held turn.", "Second queued.", "First queued.")
QUEUE_INSERT = "INSERT OR IGNORE INTO session_messages_outbox ("
QUEUE_REORDER = "UPDATE session_messages_outbox SET queue_order = ? WHERE message_id = ?"
QUEUE_DELETE = "DELETE FROM session_messages_outbox WHERE message_id = ?"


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


def verify_queue_failure_wire(cassette, *, active=None, reopened=False):
    verify_queue_scope(cassette, active=active, reopened=reopened)
    if reopened:
        return
    inserts, failed, ready, deletes, pauses = {}, [], [], [], []
    rows = (cassette / "interactions.jsonl").read_text().splitlines()
    for row in map(json.loads, rows):
        for index, step in enumerate(row["steps"]):
            payload = step.get("payload")
            if step["dir"] != "c2s" or not isinstance(payload, dict) or payload.get("cmd") != "plugin:sql|execute":
                continue
            query = " ".join(payload["args"]["query"].split())
            values = payload["args"]["values"]
            if query.startswith(QUEUE_INSERT):
                inserts[json.loads(values[2])["message"]] = values[0]
            elif query.startswith("UPDATE session_messages_outbox SET state = ?"):
                if values[0] == "failed":
                    failed.append(values[-1])
                elif values[0] == "ready":
                    ready.append((index, values[-1]))
            elif query == QUEUE_DELETE:
                deletes.extend(values)
            elif query.startswith("INSERT OR REPLACE INTO session_messages_outbox_state ("):
                pauses.append((index, values[1] is not None))
    resumed = inserts["Resume this queued message."]
    discarded = inserts["Discard this failed message."]
    if failed != [resumed, discarded] or deletes != [inserts["Start held turn."], discarded, resumed]:
        raise ValueError("The failed and discarded rows must retain their original outbox IDs")
    if len(ready) != 1 or ready[0][1] != resumed:
        raise ValueError("Retry must reset only the retained outbox row")
    retry, _ = ready[0]
    if not any(paused and index < retry for index, paused in pauses) or not any(
        not paused and index > retry for index, paused in pauses
    ):
        raise ValueError("Retry must reset the row before Resume unpauses the queue")


def verify_queue_autodelivery(agent, cassette, *, active=None, reopened=False, offline=False):
    log = agent / "turns.jsonl"
    turns = [json.loads(line) for line in log.read_text().splitlines()] if log.is_file() else []
    if offline:
        if turns:
            raise ValueError("Offline queue delivery started the provider")
        return
    prompts = list(QUEUE_DELIVERY_PROMPTS)
    if ([row["method"] for row in turns] != ["turn/start", "turn/completed", "turn/start", "turn/start"]
            or [row.get("prompt") for row in turns] != [prompts[0], None, *prompts[1:]]
            or len({row["thread"] for row in turns}) != 1 or len({row["turn"] for row in turns}) != 3
            or turns[0]["turn"] != turns[1]["turn"]):
        raise ValueError(f"Expected three ordered turns on one thread after the held turn completed: {turns}")
    verify_queue_autodelivery_wire(cassette, active=active, reopened=reopened)


def verify_queue_autodelivery_wire(cassette, *, active=None, reopened=False):
    corpus = (cassette / "interactions.jsonl").read_text()
    calls, inserted, reordered, deleted = [], {}, [], []
    for line in corpus.splitlines():
        for step in json.loads(line)["steps"]:
            payload = step.get("payload")
            if step["dir"] != "c2s" or not isinstance(payload, dict):
                continue
            if payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") in ("query", "steer", "cancel"):
                    calls.append(rpc)
            if payload.get("cmd") == "plugin:sql|execute":
                query = " ".join(payload["args"]["query"].split())
                values = payload["args"]["values"]
                if "Cancel this." in str(values):
                    raise ValueError("The cancelled edit was persisted")
                if query.startswith(QUEUE_INSERT):
                    inserted[json.loads(values[2])["message"]] = values[0]
                elif query == QUEUE_REORDER:
                    reordered.append(values)
                elif query == QUEUE_DELETE:
                    deleted.extend(values)
    if reopened:
        if calls:
            raise ValueError("Reopening the transcript dispatched another turn")
        return
    prompts = list(QUEUE_DELIVERY_PROMPTS)
    if ([call["method"] for call in calls] != ["query"] * 3
            or [call["params"]["prompt"] for call in calls] != prompts
            or len({call["params"]["id"] for call in calls}) != 1
            or (active is not None and calls[0]["params"]["id"] != active)):
        raise ValueError("Automatic queue delivery changed the prompt order or chat")
    if set(inserted) != set(prompts):
        raise ValueError("Expected the two original queued messages")
    ids = [inserted[prompt] for prompt in prompts]
    if (reordered != [[1, ids[1]], [2, ids[2]]] or deleted != ids
            or [call["params"]["options"]["userMessageId"] for call in calls] != ids):
        raise ValueError("Queue delivery changed the reordered or dispatched message IDs")


def queue_delivery_replay(source, destination):
    rows = [json.loads(line) for line in (source / "interactions.jsonl").read_text().splitlines()]
    annotated = False
    for row in rows:
        first_insert, stream_start, completion, reordered = None, None, None, []
        items = {}
        for index, step in enumerate(row["steps"]):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "plugin:sql|execute":
                args = payload["args"]
                query = " ".join(args["query"].split())
                if query.startswith(QUEUE_INSERT) and json.loads(args["values"][2])["message"] == "First queued.":
                    first_insert = index
                if query == QUEUE_REORDER:
                    reordered.append(index)
            if step["dir"] == "s2c" and payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                event = rpc.get("params", {}).get("event", {}).get("rawPayload", {}).get("event", {})
                item = event.get("item", {})
                if event.get("type") == "item.started" and item.get("type") == "agentMessage":
                    items[item["id"]] = index
                if event.get("type") == "item.completed" and item.get("text") == "Fixture still streaming.":
                    stream_start = items[item["id"]]
                if event.get("type") == "turn.completed" and stream_start is not None and completion is None:
                    completion = index
        if first_insert is None:
            continue
        if (annotated or len(reordered) != 2 or stream_start is None or completion is None
                or not first_insert < stream_start < reordered[0] < reordered[1] < completion):
            raise ValueError("Expected queue writes before streaming and before the held turn completed")
        row["input"].setdefault("pushDependencies", []).extend([
            {"step": stream_start, "requestSteps": [first_insert]},
            {"step": completion, "requestSteps": reordered},
        ])
        row["input"].setdefault("pushDelays", []).append({"step": completion, "afterStep": reordered[-1], "ms": 4000})
        annotated = True
    if not annotated:
        raise ValueError("The queue delivery recording is missing")
    shutil.copytree(source, destination)
    write_cassette(destination, rows)


def steering_prompt(mode):
    return {"edit": "Steer this fixture. Revised.",
            "keyboard-edit": "Steer this fixture. Revised. Again."}.get(mode, "Steer this fixture.")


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
    edited = [(values[-1], json.loads(values[0])["message"]) for query, values in writes
              if query.startswith("UPDATE session_messages_outbox SET delivery_payload")]
    changed = [values[1] for query, values in writes
               if query.startswith("UPDATE session_messages_outbox SET mode =") and values[0] == "steer"]
    deleted = [values[0] for query, values in writes
               if query == "DELETE FROM session_messages_outbox WHERE message_id = ?"]
    message = steer["options"]["userMessageId"]
    if inserted.get("Steer this fixture.") != message or changed != [message] or deleted.count(message) != 1:
        raise ValueError("Steer must change and clear the original queued message")
    if mode == "edit":
        discarded = inserted.get("Discard this queued draft.")
        if (discarded is None or deleted.count(discarded) != 1
                or edited != [(discarded, "Discard this queued draft. Revised."), (message, steering_prompt(mode))]):
            raise ValueError("Queue edits must preserve both original outbox IDs")
    if mode == "keyboard":
        discarded = inserted.get("Discard this queued draft.")
        if discarded is None or deleted.count(discarded) != 1 or edited:
            raise ValueError("Keyboard Edit cancellation and Backspace changed the wrong outbox rows")
    if mode == "keyboard-edit" and edited != [(message, "Steer this fixture. Revised."), (message, steering_prompt(mode))]:
        raise ValueError("Both keyboard edits must update the original outbox ID in order")
