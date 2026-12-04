"""Configure and verify the disposable stock Claude retry fixture."""

from contextlib import closing
import json
from pathlib import Path
import re
import shutil
import sqlite3

PROMPT = "Retry this synthetic Claude turn."
SYSTEM_CONTEXT = re.compile(r"(?:<system_instruction>\n.*?\n</system_instruction>\n\n)+", re.DOTALL)


def configure(database, agent, provider="claude-retry-agent"):
    claude = agent / "claude"
    shutil.copy2(Path(__file__).with_name(provider) / "claude", claude)
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("""
            INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at)
            VALUES ('claude_executable_path', ?, datetime('now'), datetime('now'), datetime('now'))
        """, (str(claude),))
        db.execute("UPDATE sessions SET agent_type='claude', model='sonnet-4-6', claude_effort_level='medium'")


def verify_delivery(agent, *, mapped=False):
    log = agent / "claude-recovery.jsonl"
    rows = [json.loads(line) for line in log.read_text().splitlines()]
    if [row["outcome"] for row in rows] != ["failed", "completed"]:
        raise RuntimeError("Expected one failed and one completed Claude delivery")
    first, retry = rows
    context = first["prompt"].removesuffix(PROMPT)
    if (first["session"] != retry["session"] or not first["prompt"].endswith(PROMPT)
            or not (SYSTEM_CONTEXT.fullmatch(context) or mapped and not context) or retry["prompt"] != PROMPT):
        raise RuntimeError("Claude Retry changed the session or user prompt")
    return {"sameSession": True, "providerInputs": 2, "failures": 1, "completions": 1, "retryPromptExact": True}
