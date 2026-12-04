"""Preserve terminal request and event order in the disposable attachment journey."""

import hashlib
import json
import shutil


TERMINAL_PATH_RULES = [
    {
        "kind": "token",
        "pattern": r"(draft-attachments/(?:<uuid:[0-9]+>|[a-f0-9-]{36})/|\.context(?:/|%2F)attachments(?:/|%2F))[A-Za-z0-9]{6}(/|%2F)(terminal-output-(?:pwd|terminal)-)",
        "placeholder": "$1<terminal-attachment-folder>$2$3",
    },
    {
        "kind": "token",
        "pattern": r"terminal-output-pwd-\d{4}-\d{2}-\d{2}T\d{2}-\d{2}-\d{2}-\d{3}Z\.txt",
        "placeholder": "terminal-output-pwd-<capture-time>.txt",
    },
    {
        "kind": "token",
        "pattern": r"terminal-output-terminal-\d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}\.txt",
        "placeholder": "terminal-output-terminal-<capture-time>.txt",
    },
]


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def annotate_terminal_capture(source, destination, *, terminals):
    shutil.copytree(source, destination)
    recording = destination / "interactions.jsonl"
    rows = [json.loads(line) for line in recording.read_text().splitlines()]
    spawns = 0
    output_terminals = 0
    for row in rows:
        spawn_steps, last_write, last_ack = {}, {}, {}
        data_handles = set()
        for index, step in enumerate(row.get("steps", [])):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            command, event = payload.get("cmd"), payload.get("event")
            if step["dir"] == "c2s" and command in ("pty_spawn", "pty_write", "pty_ack_bytes"):
                handle = payload["args"]["args"]["id"]
                if command == "pty_spawn":
                    spawn_steps[handle] = index
                    row["input"].setdefault("requestBindings", []).append({"step": index, "path": "/args/args/id"})
                elif command == "pty_write":
                    last_write[handle] = index
                else:
                    last_ack[handle] = index
            if step["dir"] == "s2c" and event in ("pty-ready", "pty-data"):
                handle = payload["payload"]["id"]
                requests = [spawn_steps[handle]]
                if event == "pty-data":
                    data_handles.add(handle)
                    requests.extend(cause for cause in (last_write.get(handle), last_ack.get(handle)) if cause is not None)
                row["input"].setdefault("pushDependencies", []).append({"step": index, "requestSteps": sorted(requests)})
        spawns += len(spawn_steps)
        output_terminals += len(data_handles)
    if (spawns, output_terminals) != (terminals, terminals):
        raise ValueError(f"The terminal cassette must include {terminals} distinct terminals with output")

    recording.write_bytes(b"\n".join(map(canonical, rows)) + b"\n")
    manifest = destination / "cassette.json"
    header = json.loads(manifest.read_text())
    content = {
        "provenance": {key: value for key, value in header["provenance"].items() if key != "recorded_at"},
        "rules": header["rules"]["hash"],
        "corpus": header.get("corpus", {}).get("hash"),
        "interactions": rows,
    }
    header["content_hash"] = "sha256:" + hashlib.sha256(canonical(content)).hexdigest()
    manifest.write_bytes(canonical(header) + b"\n")
