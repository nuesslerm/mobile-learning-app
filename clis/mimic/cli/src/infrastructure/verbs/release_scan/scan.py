"""Read RPC names from release artifacts and correlate them with Mimic traffic."""

from collections import defaultdict
import hashlib
import json
from pathlib import Path
import plistlib
import re
import struct
import subprocess
import sys


SCHEMA = "mimic-release-scan/1"
BUNDLED_FILES = {
    "conductor": "Resources/conductor-native-server",
    "orca": "Resources/orcad-template/orcad-server.js",
    "t3": "Resources/app.asar",
}
T3_ENTRY = "apps/server/dist/bin.mjs"
RPC_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_.:|-]{0,159}")


def artifact_input(app, location):
    if location.is_file():
        return location, None
    contents = location / "Contents"
    with (contents / "Info.plist").open("rb") as source:
        version = plistlib.load(source)["CFBundleShortVersionString"]
    return contents / BUNDLED_FILES[app], version


def asar_entry(archive):
    with archive.open("rb") as source:
        tag, header_size = struct.unpack("<II", source.read(8))
        if tag != 4 or not 8 <= header_size <= 16 * 1024 * 1024:
            raise ValueError("Invalid ASAR header size")
        header = source.read(header_size)
        _, length = struct.unpack_from("<II", header)
        if not 0 < length <= len(header) - 8:
            raise ValueError("Invalid ASAR header length")
        entry = json.loads(header[8:8 + length])
        for component in T3_ENTRY.split("/"):
            entry = entry["files"][component]
        if entry.get("unpacked"):
            return (archive.with_name(archive.name + ".unpacked") / T3_ENTRY).read_bytes()
        offset = int(entry["offset"])
        size = entry["size"]
        if offset < 0 or size <= 0 or 8 + header_size + offset + size > archive.stat().st_size:
            raise ValueError("Invalid T3 server entry bounds")
        source.seek(8 + header_size + offset)
        return source.read(size)


def conductor_operations(path):
    symbols = subprocess.run(
        ["nm", "-j", str(path.resolve())], check=True, capture_output=True,
    ).stdout
    names = subprocess.run(
        ["rustfilt"], input=symbols, check=True, capture_output=True,
    ).stdout.decode()
    pattern = r"conductor_native_server::([A-Za-z0-9_:]+)::__native_cmd_([A-Za-z0-9_]+)"
    for match in re.finditer(pattern, names):
        module, name = match.groups()
        yield f"plugin:sql|{name}" if module == "sql" else name, match[0]


def orca_operations(path):
    bundle = path.read_bytes()
    name = rb"[\w-]+(?:\.[\w-]+)+"
    identifier = rb"[A-Za-z_$][\w$]*"
    definitions = defaultdict(set)
    for symbol, value in re.findall(rb'(?<![\w$.])(' + identifier + rb')\s*=\s*"(' + name + rb')"', bundle):
        definitions[symbol].add(value)
    member = rb'(' + identifier + rb')\s*:\s*"(' + name + rb')"'
    mapping = rb'(?<![\w$.])(' + identifier + rb')\s*=\s*\{((?:' + member + rb'\s*,?\s*)+)\}'
    for match in re.finditer(mapping, bundle):
        for key, value in re.findall(member, match[2]):
            definitions[match[1] + b"." + key].add(value)
    reference = identifier + rb"(?:\." + identifier + rb")?"
    fields = rb'\bname:\s*(?:"(' + name + rb')"|(' + reference + rb'))\s*,\s*(?:permission|requires|access)\s*:'
    for literal, symbol in re.findall(fields, bundle):
        if literal:
            yield literal.decode(), "orcad RPC definition"
        elif len(definitions[symbol]) == 1:
            yield next(iter(definitions[symbol])).decode(), "orcad RPC definition via " + symbol.decode()


def t3_operations(bundle):
    tables = rb'\b((?:[A-Z0-9]+_)*WS_METHODS)\s*=\s*\{([^{}]*)\}'
    entries = rb'\b[A-Za-z_$][\w$]*:\s*"([\w-]+(?:\.[\w-]+)*)"'
    for table in re.finditer(tables, bundle):
        for name in re.findall(entries, table[2]):
            yield name.decode(), table[1].decode()


def invoke(app, frame):
    if app == "conductor" and frame.get("type") == "invoke":
        return frame.get("cmd"), frame.get("id")
    if app == "t3" and frame.get("_tag") == "Request":
        return frame.get("tag"), frame.get("id")
    if app == "orca":
        return frame.get("method"), frame.get("id")
    return None, None


def response(app, frame):
    if app == "conductor" and frame.get("type") == "response":
        return frame.get("id"), frame.get("ok")
    if app == "t3" and frame.get("_tag") == "Exit":
        exit_tag = frame["exit"]["_tag"]
        return frame.get("requestId"), {"Success": True, "Failure": False}.get(exit_tag)
    if app == "orca":
        return frame.get("id"), frame.get("ok")
    return None, None


def read_recording(app, paths):
    counts = defaultdict(lambda: {"requests": 0, "successfulReplies": 0, "errorReplies": 0, "unanswered": 0})
    for path in paths:
        with path.open() as source:
            for line in source:
                pending = defaultdict(dict)
                serial = defaultdict(list)
                for step in json.loads(line)["steps"]:
                    frame = step.get("payload")
                    if not isinstance(frame, dict):
                        continue
                    channel = step.get("channel")
                    if step["dir"] == "c2s":
                        name, request_id = invoke(app, frame)
                        if not isinstance(name, str) or not RPC_NAME.fullmatch(name):
                            continue
                        counts[name]["requests"] += 1
                        counts[name]["unanswered"] += 1
                        if request_id is not None:
                            if request_id in pending[channel]:
                                raise ValueError("Duplicate outstanding request ID in recording")
                            pending[channel][request_id] = name
                        elif app == "orca":
                            serial[channel].append(name)
                    elif step["dir"] == "s2c":
                        request_id, ok = response(app, frame)
                        if type(ok) is not bool:
                            continue
                        if request_id is not None:
                            name = pending[channel].pop(request_id, None)
                        elif app == "orca" and len(serial[channel]) == 1:
                            name = serial[channel].pop()
                        else:
                            name = None
                        if name is not None:
                            counts[name]["unanswered"] -= 1
                            counts[name]["successfulReplies" if ok else "errorReplies"] += 1
    return counts


def scan(app, location, recordings):
    path, version = artifact_input(app, location)
    bundled_t3 = app == "t3" and path.suffix == ".asar"
    if app == "t3":
        bundle = asar_entry(path) if bundled_t3 else path.read_bytes()
        entries = t3_operations(bundle)
    else:
        entries = conductor_operations(path) if app == "conductor" else orca_operations(path)
    definitions = defaultdict(set)
    for name, evidence in entries:
        definitions[name].add(evidence)
    if not definitions:
        raise ValueError("No RPC definitions found in the release artifact")
    with path.open("rb") as source:
        digest = hashlib.file_digest(source, "sha256").hexdigest()
    artifact = {"file": path.name, "version": version, "sha256": digest}
    if bundled_t3:
        artifact.update(entry=T3_ENTRY, entrySha256=hashlib.sha256(bundle).hexdigest())
    counts = read_recording(app, recordings)

    def observation(name):
        return counts.get(name, {"requests": 0, "successfulReplies": 0, "errorReplies": 0, "unanswered": 0})

    operations = [
        {"name": name, "evidence": sorted(definitions[name]), "observed": observation(name)}
        for name in sorted(definitions)
    ]
    unmatched = [{"name": name, "observed": counts[name]} for name in sorted(counts.keys() - definitions.keys())]
    return {
        "schema": SCHEMA, "ok": True, "app": app, "scope": "rpc", "artifact": artifact,
        "recordingCount": len(recordings),
        "counts": {"defined": len(operations), "observed": len(counts) - len(unmatched), "observedWithoutOperation": len(unmatched)},
        "operations": operations, "observedWithoutOperation": unmatched,
    }


if __name__ == "__main__":
    try:
        app, location, *recordings = sys.argv[1:]
        print(json.dumps(scan(app, Path(location), [Path(path) for path in recordings])))
    except (OSError, ValueError, KeyError, TypeError, struct.error, subprocess.CalledProcessError) as error:
        print(json.dumps({
            "schema": SCHEMA, "ok": False, "error": str(error),
            "next": "check the release artifact, recording format, and Conductor symbol tools",
        }))
        sys.exit(2)
