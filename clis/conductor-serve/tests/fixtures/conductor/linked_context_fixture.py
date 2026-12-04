"""Disposable workspace and directory inputs for the composer context comparison."""

from contextlib import closing
import json
from pathlib import Path
import sqlite3
import subprocess


LINKED_ID = "00000000-0000-4000-8000-000000000311"
LINKED_PROJECT = "00000000-0000-4000-8000-000000000312"
SAME_REPO_ID = "00000000-0000-4000-8000-000000000313"
PROMPTS = (
    "Check the linked workspace.",
    "Check after unlinking the workspace.",
    "Check the two linked folders.",
    "Check the remaining linked folder.",
    "Check after unlinking all folders.",
)
REPLIES = (
    "Fixture received the linked workspace.",
    "Fixture received no workspace link.",
    "Fixture received both linked folders.",
    "Fixture received the remaining linked folder.",
    "Fixture received no linked folders.",
)


def git(repo, *args):
    subprocess.run(["git", "-C", repo, *args], check=True, stdout=subprocess.DEVNULL)


def configure(database, repository, worktrees, agent):
    root = repository.parent.resolve()
    linked_repo = root / "linked-repository"
    git(root, "clone", "--shared", "--quiet", repository, linked_repo)
    linked = worktrees.parent / "fixture-linked-repo/fixture-bern"
    linked.parent.mkdir()
    git(linked_repo, "worktree", "add", "--quiet", "-b", "fixture-bern", linked, "HEAD")
    same = worktrees / "fixture-london"
    git(repository, "worktree", "add", "--quiet", "-b", "fixture-london", same, "HEAD")
    alpha, beta = (root / "context-folders" / name for name in ("fixture-alpha", "fixture-beta"))
    for directory in (alpha, beta):
        directory.mkdir(parents=True)
    with closing(sqlite3.connect(database)) as db, db:
        source, = db.execute("SELECT id FROM repos WHERE name='conductor-fixture'").fetchone()
        db.execute(
            "INSERT INTO repos (id,remote_url,name,default_branch,root_path,remote,storage_version) "
            "VALUES (?,?,'fixture-linked-repo','fixture-target',?,'origin',3)",
            (LINKED_PROJECT, str(repository), str(linked_repo)),
        )
        db.executemany(
            """INSERT INTO workspaces
               (local_id,id,project_id,directory_name,workspace_name,branch,state,derived_status,
                workspace_path,permission_level,remote_file_sync_enabled,intended_target_branch)
               VALUES (?,?,?,?,?,?,'ready','in-progress',?,'write',0,'fixture-target')""",
            [
                (LINKED_ID, LINKED_ID, LINKED_PROJECT, linked.name, "Fixture linked Bern", linked.name, str(linked)),
                (SAME_REPO_ID, SAME_REPO_ID, source, same.name, "Fixture same-repo London", same.name, str(same)),
            ],
        )
        db.execute(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES ('auto_rename_new_branches','false',datetime('now'),datetime('now'),datetime('now'))"
        )
    paths = [str(path) for path in (linked, alpha, beta)]
    config = agent / "linked-context.json"
    config.write_text(json.dumps({
        "candidates": paths,
        "prompts": PROMPTS,
        "replies": REPLIES,
        "contexts": [[paths[0]], [], paths[1:], [paths[2]], []],
    }))
    return config


def prepare(source, config):
    paths = json.loads(config.read_text())["candidates"]
    chooser = """
(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke || !document.body) return false;
  const invoke = bridge.invoke;
  const choices = __CHOICES__;
  const names = new Set(choices.filter(Boolean).map(path => path.split("/").at(-1)));
  function markPickerRows() {
    let popup = document.querySelector("input[placeholder='Search workspaces...']")?.parentElement;
    while (popup && !popup.textContent.includes("Browse...")) popup = popup.parentElement;
    if (!popup || popup === document.body) return;
    for (const element of popup.querySelectorAll("*")) {
      const name = element.textContent.trim();
      if (element.childElementCount === 0 && names.has(name)) element.dataset.wfDirectoryRow = name;
    }
  }
  new MutationObserver(markPickerRows).observe(document.body, {subtree: true, childList: true, characterData: true});
  let opens = 0;
  bridge.invoke = async function(command, args, options) {
    if (command !== "plugin:dialog|open") return invoke.call(this, command, args, options);
    if (args.options?.directory !== true || args.options.multiple === true || opens >= choices.length) {
      throw new Error("Expected the fixture's single-directory chooser");
    }
    const selected = choices[opens++];
    document.body.dataset.wfDirectoryChooserCount = String(opens);
    return selected;
  };
  return true;
})()
"""
    choices = json.dumps([None, paths[1], paths[2], paths[1]])
    return f"({source}) && ({chooser.replace('__CHOICES__', choices)})"


def verify_turns(agent, database, worktrees):
    config = json.loads((agent / "linked-context.json").read_text())
    turns = [json.loads(line) for line in (agent / "linked-context.log").read_text().splitlines()]
    if [turn["prompt"] for turn in turns] != list(PROMPTS) or [turn["directories"] for turn in turns] != config["contexts"]:
        raise ValueError("The provider received an unexpected workspace or directory context")
    if len({turn["thread"] for turn in turns}) != 1 or len({turn["checkout"] for turn in turns}) != 1:
        raise ValueError("The context journey switched chats or primary checkouts")
    checkout = Path(turns[0]["checkout"])
    if checkout.parent != worktrees.resolve() or not (checkout / ".git").is_file():
        raise ValueError("The provider did not use the primary disposable Git checkout")
    with closing(sqlite3.connect(database)) as db:
        links, folders = db.execute(
            "SELECT linked_workspace_ids,linked_directory_paths FROM workspaces WHERE local_id NOT IN (?,?)",
            (LINKED_ID, SAME_REPO_ID),
        ).fetchone()
    if any(json.loads(value) for value in (links, folders) if value):
        raise ValueError("The final workspace retained context after unlinking")
    return {"providerTurns": len(turns), "contextCounts": [len(turn["directories"]) for turn in turns]}


def verify_capture(cassette):
    calls = []
    writes = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        pending = {}
        for step in json.loads(line).get("steps", []):
            value = step.get("payload")
            if not isinstance(value, dict):
                continue
            if step["dir"] == "s2c" and value.get("type") == "response" and step.get("rid") in pending:
                if value.get("ok") is not True:
                    raise ValueError("A linked-context write failed")
                writes.append(pending.pop(step["rid"]))
            if step["dir"] != "c2s":
                continue
            if value.get("cmd") == "rpc_to_sidecar":
                envelope = json.loads(value["args"]["line"])
                if envelope.get("method") == "query":
                    calls.append(envelope["params"])
            if value.get("cmd") == "plugin:sql|execute":
                query = value["args"]["query"]
                if query.startswith("UPDATE workspaces SET linked_"):
                    pending[step["rid"]] = (query.split()[3], value["args"]["values"][0])
        if pending:
            raise ValueError("A linked-context write has no recorded reply")
    if len(calls) != len(PROMPTS) or len({call["id"] for call in calls}) != 1:
        raise ValueError("Expected five native queries in the same chat")
    linked = "/fixture/trial/fixture/renderer/conductor/workspaces/fixture-linked-repo/fixture-bern"
    alpha, beta = (f"/fixture/trial/context-folders/fixture-{name}" for name in ("alpha", "beta"))
    contexts = ([linked], [], [alpha, beta], [beta], [])
    for call, prompt, expected in zip(calls, PROMPTS, contexts):
        directories = call["options"].get("additionalDirectories", [])
        if call["message"] != prompt or [path.removeprefix("/private") for path in directories] != expected:
            raise ValueError("The native query did not carry its exact linked context")
    workspace_writes = [json.loads(value) if value else [] for column, value in writes if column == "linked_workspace_ids"]
    directory_writes = [json.loads(value) if value else [] for column, value in writes if column == "linked_directory_paths"]
    if workspace_writes != [[LINKED_ID], []] or [
        [path.removeprefix("/private") for path in row] for row in directory_writes
    ] != [[alpha], [alpha, beta], [beta], []]:
        raise ValueError("The recording did not show the expected link, deduplication and unlink writes")
    return {"recordedTurns": len(calls), "acknowledgedLinkWrites": len(writes)}
