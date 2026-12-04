"""Synthetic chooser and clipboard input shared by the desktop comparisons."""

import base64
from collections import defaultdict, deque
import json
from pathlib import Path
import re


NOTE = b"Synthetic fixture text for attachment\n"
PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNY8B8AAkIBoAPyTn0AAAAASUVORK5CYII=")
SHORT = "First Markdown line\n- retained hyphen"
LONG = "".join(f"Fixture clipboard row {i:03d}.\n" for i in range(200))
SCENARIOS = (
    ("Inspect chosen files.", "Fixture read both chosen files."),
    ("Inspect dropped files. Now.", "Fixture read both dropped files."),
    ("Inspect clipboard files.", "Fixture read both clipboard files."),
)
ATTACHMENT_PATH_RULES = [
    {
        "kind": "token",
        "pattern": (
            r"(draft-attachments/(?:<uuid:[0-9]+>|[a-f0-9-]{36})/|"
            r"\.context(?:/|%2F)attachments(?:/|%2F))[A-Za-z0-9]{6}(/|%2F)"
            r"(fixture-note\.txt|fixture-image\.png|clipboard-image\.png|pasted_text_[^/\s\"%]+\.txt)"
        ),
        "placeholder": "$1<composer-attachment-directory>$2$3",
    },
    {
        "kind": "token",
        "pattern": r"pasted_text_[0-9T:_.-]+Z?\.txt",
        "placeholder": "pasted_text_<capture-time>.txt",
    },
]


def configure(agent):
    note, image = agent / "fixture-note.txt", agent / "fixture-image.png"
    note.write_bytes(NOTE)
    image.write_bytes(PNG)
    config = agent / "composer-attachments.json"
    config.write_text(json.dumps({
        "files": [str(note), str(image)], "short": SHORT, "long": LONG,
        "scenarios": SCENARIOS,
    }))
    return config


def prepare(source, config, restore_origin=None):
    chooser = """
(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke || !document.body) return false;
  const invoke = bridge.invoke;
  let opens = 0;
  bridge.invoke = async function(command, args, options) {
    if (command === "plugin:dialog|open") {
      opens++;
      document.body.dataset.wfChooserCount = String(opens);
      if (opens === 2) return null;
      if (opens === 1 || opens === 3) return __FILES__;
      throw new Error("Unexpected attachment chooser call");
    }
    return invoke.call(this, command, args, options);
  };
  return true;
})()
"""
    files = json.dumps(json.loads(config.read_text())["files"])
    expression = f"({source}) && ({chooser.replace('__FILES__', files)})"
    return prepare_restore(expression, restore_origin) if restore_origin else expression


def prepare_restore(source, origin):
    restore = """
(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke) return false;
  const invoke = bridge.invoke;
  bridge.invoke = async function(command, args, options) {
    const result = await invoke.call(this, command, args, options);
    if (command === "materialize_local_path_attachment" && result?.kind === "written") {
      const restored = await fetch(__RESTORE_URL__, {
        method: "POST",
        body: JSON.stringify([args.sourcePath, args.destinationPath]),
      });
      if (restored.status !== 204) throw new Error("The recorded fixture attachment could not be restored");
    }
    return result;
  };
  return true;
})()
"""
    url = json.dumps(origin + "/fixture/attachment-copy")
    return f"({source}) && ({restore.replace('__RESTORE_URL__', url)})"


class ReplayFiles:
    def __init__(self, config, worktrees, profile, cassette, *, generated_files=None):
        self.inputs = {Path(path).resolve() for path in json.loads(config.read_text())["files"]} if config else set()
        self.generated_files = {"clipboard-image.png": PNG, **(generated_files or {})}
        self.worktrees = worktrees.resolve()
        self.drafts = (
            profile / "renderer/Library/Application Support/com.conductor.app/draft-attachments"
        ).resolve()
        self.restored = set()
        self.workspace_aliases = defaultdict(deque)
        for line in (cassette / "interactions.jsonl").read_text().splitlines():
            for step in json.loads(line).get("steps", []):
                payload = step.get("payload")
                if step["dir"] != "c2s" or not isinstance(payload, dict) or (
                    payload.get("cmd") != "materialize_local_path_attachment"
                ):
                    continue
                path = Path(payload["args"]["destinationPath"])
                if path.parts[-4:-2] != (".context", "attachments"):
                    continue
                if not re.fullmatch(r"[A-Za-z0-9]{6}", path.parent.name):
                    raise ValueError("Invalid recorded attachment directory")
                self.workspace_aliases[self.file_key(path.name)].append(Path(*path.parts[-4:]))

    @staticmethod
    def file_key(name):
        return "pasted-text" if re.fullmatch(r"pasted_text_[0-9T:_.-]+Z?\.txt", name) else name

    def location(self, path):
        if path.is_relative_to(self.drafts):
            parts = path.relative_to(self.drafts).parts
            if len(parts) == 3 and re.fullmatch(r"[a-f0-9-]{36}", parts[0]) and re.fullmatch(r"[A-Za-z0-9]{6}", parts[1]):
                return "draft"
        if path.is_relative_to(self.worktrees):
            parts = path.relative_to(self.worktrees).parts
            if len(parts) == 5 and parts[1:3] == (".context", "attachments") and re.fullmatch(r"[A-Za-z0-9]{6}", parts[3]):
                return "workspace"
        raise ValueError("The attachment path is outside the disposable fixture directories")

    def copy(self, paths):
        source, destination = (Path(path).resolve() for path in paths)
        if source.name != destination.name or destination in self.restored:
            raise ValueError("Unexpected attachment copy")
        name = source.name
        if name == "fixture-note.txt":
            blob = NOTE
        elif name == "fixture-image.png":
            blob = PNG
        elif name in self.generated_files:
            blob = self.generated_files[name]
        elif re.fullmatch(r"pasted_text_[0-9T:_.-]+Z?\.txt", name):
            blob = LONG.encode()
        else:
            raise ValueError("Unknown fixture attachment")
        source_location = "input" if source in self.inputs else self.location(source)
        target_location = self.location(destination)
        if (source_location, target_location) not in (("input", "draft"), ("draft", "workspace")):
            raise ValueError("Unexpected attachment copy direction")
        if not source.exists() and source_location == "draft" and name not in ("fixture-note.txt", "fixture-image.png"):
            # The clipboard staging upload lives on the asset transport, outside the native command cassette.
            source.parent.mkdir(parents=True, exist_ok=True)
            source.write_bytes(blob)
        if source.read_bytes() != blob:
            raise ValueError("The fixture attachment bytes changed")
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(blob)
        if target_location == "workspace":
            aliases = self.workspace_aliases[self.file_key(name)]
            if not aliases:
                raise ValueError("The cassette has no recorded workspace attachment for the copy")
            alias = (destination.parents[3] / aliases.popleft()).resolve()
            if self.location(alias) != "workspace":
                raise ValueError("A recorded attachment alias escaped the workspace")
            alias.parent.mkdir(parents=True, exist_ok=True)
            alias.write_bytes(blob)
        self.restored.add(destination)



def verify(agent, worktrees, mode):
    receipt = agent / "composer-attachments.log"
    turns = agent / "turns.log"
    if mode == "replay":
        if receipt.exists() or turns.exists():
            raise ValueError("Offline replay started the provider")
        return {"providerTurns": 0}
    entries = [json.loads(line) for line in receipt.read_text().splitlines()]
    if turns.read_text().splitlines() != ["turn/start"] * len(SCENARIOS) or [
        item["prompt"] for item in entries
    ] != [prompt for prompt, _ in SCENARIOS] or len({item["thread"] for item in entries}) != 1:
        raise ValueError("Expected three attachment turns in the original chat")
    received = set()
    for entry in entries:
        paths = [Path(name).resolve(strict=True) for name in entry["paths"]]
        expected = [LONG.encode(), PNG] if entry["prompt"] == SCENARIOS[-1][0] else [NOTE, PNG]
        if len(paths) != 2 or not all(path.is_relative_to(worktrees.resolve()) for path in paths):
            raise ValueError("Attachment delivery did not use two disposable workspace files")
        if sorted(path.read_bytes() for path in paths) != sorted(expected) or received.intersection(paths):
            raise ValueError("Incorrect bytes or a previously sent attachment was reused")
        received.update(paths)
    return {"providerTurns": len(entries), "attachmentsVerified": len(received)}


def verify_capture(cassette):
    queries = []
    copies = 0
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        pending = set()
        for step in json.loads(line).get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            command = payload.get("cmd")
            if step["dir"] == "c2s" and command == "materialize_local_path_attachment":
                pending.add(step["rid"])
            if step["dir"] == "s2c" and payload.get("type") == "response" and step.get("rid") in pending:
                if payload.get("ok") is not True or payload.get("result") != {"kind": "written"}:
                    raise ValueError("A local attachment copy did not receive a successful reply")
                pending.remove(step["rid"])
                copies += 1
            if step["dir"] == "c2s" and command == "rpc_to_sidecar":
                envelope = json.loads(payload["args"]["line"])
                if envelope.get("method") == "query":
                    queries.append(envelope["params"])
        if pending:
            raise ValueError("A local attachment copy has no recorded reply")

    if len(queries) != len(SCENARIOS) or len({query["id"] for query in queries}) != 1:
        raise ValueError("Expected three attachment sends in one original chat")
    received = set()
    for (prompt, _), query in zip(SCENARIOS, queries):
        contents = query["message"]
        if contents != query["prompt"] or prompt not in contents or SHORT in contents:
            raise ValueError("The recorded send changed its prompt or included the cleared clipboard text")
        enrichment = query["options"]["localMessageEnrichment"]
        paths = enrichment["attachmentPaths"] + enrichment["attachmentFilePaths"]
        if len(set(paths)) != 2 or received.intersection(paths) or any(
            not Path(path).is_relative_to(Path(".context/attachments")) for path in paths
        ):
            raise ValueError("The capture did not send two distinct new workspace attachments")
        names = {Path(path).name for path in paths}
        if prompt == SCENARIOS[-1][0]:
            long_text = [name for name in names if name.startswith("pasted_text_") and name.endswith(".txt")]
            if len(long_text) != 1 or names - set(long_text) != {"clipboard-image.png"}:
                raise ValueError(f"Unexpected clipboard attachments: {names}")
        elif names != {"fixture-note.txt", "fixture-image.png"}:
            raise ValueError(f"Unexpected external attachments: {names}")
        received.update(paths)
    if copies != 14:
        raise ValueError(f"Expected 14 recorded attachment copies, found {copies}")
    return {"recordedQueries": len(queries), "acknowledgedLocalCopies": copies}
