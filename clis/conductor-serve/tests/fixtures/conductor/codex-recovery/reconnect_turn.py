"""Coordinate the three fixture items with the loopback transport boundaries."""
import json
from time import monotonic, sleep

PROMPT = "Stream across the fixture reconnect."
FIRST = "Fixture first item before reconnect."
OUTAGE = "Fixture middle item during outage."
LAST = "Fixture final item after reconnect."
CONTROL = ("socket-dropped", "outage-item-emitted", "socket-reconnected")


def await_marker(directory, name, timeout=15):
    deadline = monotonic() + timeout
    while not (directory / name).is_file():
        if monotonic() >= deadline:
            raise TimeoutError(f"Fixture reconnect did not reach {name}")
        sleep(0.02)


def complete(directory, thread, turn, record, stream_reply, finish):
    stream_reply(turn, FIRST)
    record("reconnect/item", thread=thread, turn=turn, position="before")
    await_marker(directory, CONTROL[0])
    stream_reply(turn, OUTAGE)
    record("reconnect/item", thread=thread, turn=turn, position="outage")
    (directory / CONTROL[1]).touch()
    await_marker(directory, CONTROL[2])
    reply = stream_reply(turn, LAST)
    record("reconnect/item", thread=thread, turn=turn, position="after")
    finish(turn, "completed", reply)
    record("turn/completed", thread=thread, turn=turn)


def verify_provider(path):
    events = [json.loads(line) for line in path.read_text().splitlines()]
    if [event["method"] for event in events] != ["turn/start", "reconnect/item", "reconnect/item", "reconnect/item", "turn/completed"]:
        raise ValueError("Codex did not handle exactly one reconnect turn")
    if len({(event["thread"], event["turn"]) for event in events}) != 1 or events[0]["prompt"] != PROMPT:
        raise ValueError("The stream changed its provider conversation or turn")
    if [event["position"] for event in events[1:4]] != ["before", "outage", "after"]:
        raise ValueError("The three items did not straddle the disconnect")


def verify_relay(proof):
    events = [json.loads(line) for line in proof.read_text().splitlines()]
    if [(event["connection"], event["event"]) for event in events] != [
        (1, "upgraded"), (1, "dropped"), (2, "upgraded"), (2, "reconnected"),
    ]:
        raise ValueError("Expected one outage and one replacement WebSocket")


def verify_wire(cassette, *, active=None, reopened=False, mapped=False):
    queries, completed = [], []
    for interaction in map(json.loads, (cassette / "interactions.jsonl").read_text().splitlines()):
        for step in interaction["steps"]:
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "rpc_to_sidecar":
                rpc = json.loads(payload["args"]["line"])
                if rpc.get("method") == "query":
                    params = rpc["params"]
                    queries.append((interaction["id"], params["id"], params["options"]["turnId"], params["prompt"]))
            elif step["dir"] == "s2c" and payload.get("event") == "rpc_from_sidecar":
                rpc = json.loads(payload["payload"]["line"])
                params = rpc.get("params", {})
                native = params.get("event", {})
                event = native.get("rawPayload", {}).get("event", {})
                text = event.get("item", {}).get("text")
                if event.get("type") == "item.completed" and text in (FIRST, OUTAGE, LAST):
                    completed.append((interaction["id"], params["id"], native["turnId"], text))
    if reopened:
        if queries:
            raise ValueError("Reopening replayed the original Codex turn")
        return
    if len(queries) != 1 or queries[0][3] != PROMPT:
        raise ValueError("Expected one native query for the reconnect fixture")
    original, chat, turn, _ = queries[0]
    if active is not None and chat != active:
        raise ValueError("The restarted turn was in a different chat")
    expected = [FIRST, OUTAGE, LAST] if mapped else [FIRST, LAST]
    if [item[3] for item in completed] != expected:
        raise ValueError("Reconnect delivered unexpected items or reordered the original turn")
    first, *recovered = completed
    replacement = recovered[0][0]
    if first[:3] != (original, chat, turn) or replacement == original or any(
        item[:3] != (replacement, chat, turn) for item in recovered
    ):
        raise ValueError("The reconnect must deliver the original chat and turn over one replacement socket")
