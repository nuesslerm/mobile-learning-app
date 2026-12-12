"""Verify stock Sonnet queue delivery and chat identity."""

from contextlib import closing
import json
import sqlite3

from claude_retry_fixture import SYSTEM_CONTEXT

PROMPTS = ("Prime this fixture conversation.", "Start held turn.", "Resume this queued message.")


def verify_delivery(database, agent):
    log = agent / "claude-queue.jsonl"
    events = [json.loads(line) for line in log.read_text().splitlines()]
    deliveries = [event for event in events if event["prompt"] is not None]
    if [row["outcome"] for row in deliveries] != ["primed", "held", "completed"]:
        raise RuntimeError("Expected one priming delivery, one held turn and one resumed follow-up")
    primed, held, resumed = deliveries
    initial_context = primed["prompt"].removesuffix(PROMPTS[0])
    if (not primed["prompt"].endswith(PROMPTS[0]) or not SYSTEM_CONTEXT.fullmatch(initial_context)
            or held["prompt"] != PROMPTS[1] or resumed["prompt"] != PROMPTS[2]
            or primed["session"] != held["session"]):
        raise RuntimeError("Sonnet queue changed the delivered user text or the active provider session")

    with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
        rows = db.execute("SELECT session_id, content FROM session_messages WHERE role='user'").fetchall()
    chats = []
    for prompt in PROMPTS:
        matches = [session for session, value in rows if isinstance(value, str) and prompt in value]
        if len(matches) != 1:
            raise RuntimeError("A Sonnet queue prompt was missing or duplicated in history")
        chats.extend(matches)
    if len(set(chats)) != 1:
        raise RuntimeError("Sonnet queue delivery moved to another Conductor chat")

    return {
        "sameChat": True,
        "queuedDeliveries": 1,
        "providerSessionReused": held["session"] == resumed["session"],
        "followUpLaunch": resumed["launch"],
        "providerInterrupts": sum(row["outcome"] == "interrupt" for row in events),
    }
