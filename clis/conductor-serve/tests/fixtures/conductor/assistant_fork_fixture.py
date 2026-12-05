"""Verify distinct transcripts when forking a stock assistant reply."""

from contextlib import closing
import sqlite3


TRANSCRIPT_PATH_RULES = [
    {
        "kind": "token",
        "pattern": r"draft-attachments/(<uuid:[0-9]+>|[a-f0-9-]{36})/[A-Za-z0-9]{6}/Transcript of ",
        "placeholder": "draft-attachments/$1/<transcript-folder>/Transcript of ",
    },
    {
        "kind": "token",
        "pattern": r"\.context/attachments/[A-Za-z0-9]{6}/Transcript of ",
        "placeholder": ".context/attachments/<transcript-folder>/Transcript of ",
    },
    {
        "kind": "token",
        "pattern": r"\.context%2Fattachments%2F[A-Za-z0-9]{6}%2FTranscript%20of%20",
        "placeholder": ".context%2Fattachments%2F<transcript-folder>%2FTranscript%20of%20",
    },
]


def verify_fork(database, agent, mode):
    log = agent / "transcript-threads.log"
    if mode == "replay":
        if log.exists():
            raise ValueError("Offline assistant-fork replay invoked the fixture provider")
        return {"providerTurns": 0}

    threads = log.read_text().splitlines()
    if len(threads) != 2 or len(set(threads)) != 2:
        raise ValueError("Expected distinct source and destination provider threads")

    with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
        rows = db.execute("SELECT session_id,content FROM session_messages").fetchall()
    pairs = (
        ("Populate older closed chat fixture.", "Fixture warm-up complete."),
        ("Read attached transcript.", "Fixture read the closed transcript."),
    )
    sessions = set()
    for prompt, reply in pairs:
        prompt_sessions = {session for session, value in rows if isinstance(value, str) and prompt in value}
        reply_sessions = {session for session, value in rows if isinstance(value, str) and reply in value}
        if len(prompt_sessions) != 1 or prompt_sessions != reply_sessions:
            raise ValueError("The fork prompt and reply did not appear in the same unique chat")
        sessions.update(prompt_sessions)
    if len(sessions) != 2:
        raise ValueError("The source and forked transcripts shared a chat")
    return {"separateChats": True, "providerTurns": len(threads)}
