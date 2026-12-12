"""Write a derived fixture cassette with its updated content hash."""

import hashlib
import json


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def write_cassette(destination, rows):
    (destination / "interactions.jsonl").write_bytes(b"\n".join(map(canonical, rows)) + b"\n")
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
