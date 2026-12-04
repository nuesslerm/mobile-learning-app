"""Verify what reached the scripted provider in the file-tree journey."""

import json
from pathlib import Path
from urllib.parse import quote


ATTACHMENT_PATH_RULE = {
    "kind": "token",
    "pattern": (
        r"(draft-attachments/(?:<uuid:[0-9]+>|[a-f0-9-]{36})/|"
        r"\.context(?:/|%2F)attachments(?:/|%2F))[A-Za-z0-9]{6}(/|%2F)(README\.md)"
    ),
    "placeholder": "$1<readme-attachment-directory>$2$3",
}


def verify_deliveries(agent, worktrees, repository, mode):
    receipt = agent / "file-tree.log"
    turns = agent / "turns.log"
    if mode == "replay":
        if receipt.exists() or turns.exists():
            raise ValueError("Offline replay started the provider")
        return {"providerTurns": 0}
    deliveries = [json.loads(line) for line in receipt.read_text().splitlines()]
    if turns.read_text().splitlines() != ["turn/start"] * 3 or [
        item["action"] for item in deliveries
    ] != ["context-menu", "row-button", "drag"]:
        raise ValueError("Expected one provider delivery for each file-tree action")
    menu, row, drag = deliveries
    if menu["thread"] != drag["thread"] or menu["thread"] == row["thread"]:
        raise ValueError("The file actions were delivered to the wrong chat")
    blobs = [Path(item["path"]).resolve(strict=True) for item in deliveries]
    expected_bytes = (repository / "README.md").read_bytes()
    if not all(path.is_relative_to(worktrees.resolve()) for path in blobs) or any(
        path.read_bytes() != expected_bytes for path in blobs
    ):
        raise ValueError("A delivered path did not contain the fixture README")
    return {"fileTree": True, "treeDrag": True, "providerTurns": 3}


def verify_capture(cassette):
    writes = []
    queries = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        pending = {}
        for step in json.loads(line).get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            command = payload.get("cmd")
            if step["dir"] == "c2s" and command == "materialize_local_path_attachment":
                pending[step["rid"]] = payload["args"]
            if step["dir"] == "s2c" and payload.get("type") == "response" and step.get("rid") in pending:
                write = pending.pop(step["rid"])
                if payload.get("ok") is not True or payload.get("result") != {"kind": "written"}:
                    raise ValueError("The attachment materialization did not receive a successful reply")
                writes.append(write)
            if step["dir"] == "c2s" and command == "rpc_to_sidecar":
                envelope = json.loads(payload["args"]["line"])
                if envelope.get("method") == "query":
                    queries.append((envelope["params"], len(writes)))
        if pending:
            raise ValueError("An attachment materialization is missing its reply")

    if len(queries) != 3 or len(writes) != 2:
        raise ValueError("Expected three recorded sends and two writes for the dragged copy")
    stage, final = writes
    if stage["destinationPath"] != final["sourcePath"]:
        raise ValueError("The final materialization did not use the draft copy")
    destination = Path(final["destinationPath"])
    workspace = destination.parents[3]
    relative = destination.relative_to(workspace).as_posix()
    if not relative.startswith(".context/attachments/") or destination.name != "README.md" or (
        Path(stage["sourcePath"]) != workspace / "README.md"
    ):
        raise ValueError("The recorded writes did not copy the checkout README to its attachment directory")

    threads = []
    expected = [
        ("File menu draft stays here.", "README.md", 0),
        ("Sibling draft stays here.", "README.md", 0),
        ("Read the fixture tree attachment.", relative, 2),
    ]
    for (query, written), (draft, path, expected_writes) in zip(queries, expected):
        enrichment = query["options"]["localMessageEnrichment"]
        message = f"{draft}@⟦README.md⟧({quote(path, safe='')})"
        if (query["message"], query["prompt"]) != (message, message) or (
            enrichment["attachmentPaths"] != [path] or enrichment["attachmentFilePaths"] or written != expected_writes
        ):
            raise ValueError("The recorded send did not use its expected file reference and write order")
        threads.append(query["id"])
    if threads[0] != threads[2] or threads[0] == threads[1]:
        raise ValueError("The recorded sends crossed chat tabs")
    return {"recordedQueries": len(queries), "acknowledgedFileWrites": len(writes)}
