"""Synthetic Todos file delivered through the desktop composer."""

from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess
from urllib.parse import quote, unquote

TODO = ".context/todos.md"
CONTENTS = "- [x] Inventory fixture\n- [ ] Verify fixture\n"
PROMPT = "Read the fixture todos."
ENCODED_PATH = quote("/fixture/conductor", safe="")
TODO_PATH_RULE = {
    "kind": "token",
    "pattern": (
        r"(%2Ffixture%2Fconductor%2Frenderer%2Fconductor%2Fworkspaces%2Fconductor-fixture%2F)"
        r"[a-z0-9-]+(%2F\.context%2Ftodos\.md)"
    ),
    "placeholder": "$1<todo-workspace>$2",
}


def encoded_masks(fixture):
    root = fixture.resolve()
    encoded_root = quote(str(root), safe="")
    encoded_temp = quote(str(root.parent.parent) + "/", safe="")
    return f"{encoded_root}={ENCODED_PATH},{encoded_temp}={quote('/fixture/tmp/', safe='')}"


def configure(repository, agent, database):
    with closing(sqlite3.connect(database)) as db, db:
        db.execute(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES ('auto_rename_new_branches','false',datetime('now'),datetime('now'),datetime('now'))"
        )
    path = repository / TODO
    path.parent.mkdir(exist_ok=True)
    path.write_text(CONTENTS)
    env = {**os.environ, "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z"}

    def git(*args):
        return subprocess.check_output(
            ["git", "-C", repository, "-c", "user.name=Fixture User", "-c", "user.email=fixture@example.invalid",
             "-c", "commit.gpgsign=false", *args], env=env, text=True,
        ).strip()

    git("add", "--force", TODO)
    git("commit", "--quiet", "-m", "Seed fixture todos")
    commit = git("rev-parse", "HEAD")
    origin = repository.parent / "todo-origin.git"
    git("clone", "--bare", "--shared", "--quiet", repository, origin)
    git("remote", "set-url", "origin", origin)
    git("update-ref", "refs/remotes/origin/fixture-target", commit)
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("UPDATE repos SET remote_url=? WHERE name='conductor-fixture'", (str(origin),))
    (agent / "todo-mention.json").write_text(json.dumps({"path": TODO, "prompt": PROMPT, "contents": CONTENTS}))
    return commit


def verify_turn(agent, worktrees):
    receipt = json.loads((agent / "todo-mention.log").read_text())
    path = Path(receipt["path"]).resolve(strict=True)
    if path.parents[2] != worktrees.resolve() or path.read_text() != CONTENTS:
        raise ValueError("The provider did not inspect the original disposable Todos file")
    return {"providerTurns": 1, "checked": 1, "pending": 1}


def verify_capture(cassette):
    queries = []
    copies = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        for step in json.loads(line).get("steps", []):
            value = step.get("payload")
            if step["dir"] != "c2s" or not isinstance(value, dict):
                continue
            if value.get("cmd") == "materialize_local_path_attachment":
                copies.append(value)
            if value.get("cmd") == "rpc_to_sidecar":
                envelope = json.loads(value["args"]["line"])
                if envelope.get("method") == "query":
                    queries.append(envelope["params"])
    query, = queries
    options = query["options"]["localMessageEnrichment"]
    path, = options["attachmentPaths"]
    if not path.startswith("/") or not path.endswith("/" + TODO) or path not in unquote(query["prompt"]):
        raise ValueError("The native turn did not reference the original Todos file")
    if PROMPT not in query["message"] or copies or options.get("attachmentFilePaths"):
        raise ValueError("The Todos mention changed the prompt or materialized an unexpected copy")
    return {"recordedTurns": 1, "recordedCopies": 0}
