"""Lossless screenshot archives and verification by manifest."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from functools import partial
from hashlib import sha256
import io
from itertools import islice
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tarfile
import tempfile

from ..infrastructure.crawl_document import encode

SCHEMA = "fuzzer-screenshot-archive/1"
VERSIONED_SCHEMA = "fuzzer-screenshot-archive/2"
MANIFEST = "manifest.json"
PNG = b"\x89PNG\r\n\x1a\n"
SOURCE = re.compile(r"crawl-screenshots/[0-9a-f]{64}/[0-9a-f]{64}\.png\Z")
HASH = re.compile(r"[0-9a-f]{64}\Z")


def _digest(data):
    return sha256(data).hexdigest()


def _dimensions(data):
    if data[:8] != PNG or data[12:16] != b"IHDR" or len(data) < 24:
        raise ValueError("A crawl screenshot must be a PNG image")
    return struct.unpack(">II", data[16:24])


def _webp_dimensions(data):
    if (len(data) < 25 or data[:4] != b"RIFF" or data[8:16] != b"WEBPVP8L"
            or data[20] != 0x2F):
        raise ValueError("A compressed crawl screenshot must be a lossless WebP image")
    size = int.from_bytes(data[21:25], byteorder="little")
    return (size & 0x3FFF) + 1, ((size >> 14) & 0x3FFF) + 1


def _write_member(tar, name, data):
    info = tarfile.TarInfo(name)
    info.size = len(data)
    tar.addfile(info, io.BytesIO(data))


def _write_manifest(tar, entries):
    schema = SCHEMA if len({entry["source"] for entry in entries}) == len(entries) else VERSIONED_SCHEMA
    _write_member(tar, MANIFEST, encode({"schema": schema, "images": entries}).encode())


def _compress(source, destination):
    if shutil.which("cwebp"):
        command = ["cwebp", "-quiet", "-lossless", "-exact", "-z", "6", str(source), "-o", str(destination)]
    else:
        command = ["ffmpeg", "-v", "error", "-y", "-i", str(source), "-frames:v", "1",
                   "-c:v", "libwebp", "-lossless", "1", "-compression_level", "6", str(destination)]
    try:
        proc = subprocess.run(command, capture_output=True, timeout=60, check=False)
    except FileNotFoundError as error:
        raise ValueError("Install the WebP tools to compress crawl screenshots") from error
    except subprocess.TimeoutExpired as error:
        raise ValueError(f"Screenshot compression timed out for {source.name}") from error
    if proc.returncode:
        raise ValueError(f"Unable to compress {source.name}: {proc.stderr.decode(errors='replace').strip()}")
    return destination.read_bytes()


def _encode_capture(capture, directory):
    name, source = capture
    image = source.read_bytes()
    width, height = _dimensions(image)
    compressed = directory / f"{_digest(name.encode())}.webp"
    try:
        webp = _compress(source, compressed)
    finally:
        compressed.unlink(missing_ok=True)
    digest = _digest(webp)
    entry = {"source": name, "member": f"images/{digest}.webp", "width": width, "height": height,
             "sha256": digest, "sourceSha256": _digest(image)}
    return entry, webp


def create(stores, output):
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    inputs = {}
    for store in stores:
        store = store.resolve()
        for source in sorted((store / "crawl-screenshots").glob("*/*.png")):
            key = source.relative_to(store).as_posix()
            if not SOURCE.fullmatch(key):
                raise ValueError(f"Unrecognized crawl screenshot path {key}")
            known = inputs.setdefault(key, source)
            if known != source and _digest(known.read_bytes()) != _digest(source.read_bytes()):
                raise ValueError(f"Conflicting screenshot files share the key {key}")
    if not inputs:
        raise ValueError("No crawl screenshots found in the selected stores")

    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        directory = Path(temp)
        archive = directory / "screenshots.tar"
        entries = []
        written = set()
        workers = 4
        captures = iter(sorted(inputs.items()))
        encode_capture = partial(_encode_capture, directory=directory)
        with ThreadPoolExecutor(max_workers=workers) as pool, tarfile.open(archive, "w") as tar:
            while batch := tuple(islice(captures, workers)):
                for entry, webp in pool.map(encode_capture, batch):
                    member = entry["member"]
                    if member not in written:
                        _write_member(tar, member, webp)
                        written.add(member)
                    entries.append(entry)
            _write_manifest(tar, entries)
        receipt = verify(archive)
        archive.replace(output)
    return {**receipt, "archive": str(output), "sourceBytes": sum(source.stat().st_size for source in inputs.values())}


def verify(archive):
    try:
        return _verify(archive)
    except (AttributeError, KeyError, TypeError, tarfile.TarError) as error:
        raise ValueError("Invalid screenshot archive") from error


def compact(archives, captures, output):
    if not captures:
        raise ValueError("SQLite has no screenshot references")
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    with ExitStack() as stack, tempfile.TemporaryDirectory(dir=output.parent) as temp:
        available = {}
        for path in sorted({path.resolve() for path in archives}):
            verified = verify(path)
            source_tar = stack.enter_context(tarfile.open(path, "r:"))
            for entry in verified["images"]:
                source = entry["source"]
                if source in captures:
                    available.setdefault(source, {}).setdefault(entry["sourceSha256"], (source_tar, entry))

        archive = Path(temp) / "screenshots.tar"
        entries = []
        written = set()
        with tarfile.open(archive, "w") as tar:
            for source, expected in sorted(captures.items()):
                candidates = available.get(source, {})
                if not expected:
                    if len(candidates) != 1:
                        raise ValueError(f"SQLite has no hash for screenshot {source} and the archive match is not unique")
                    expected = candidates
                elif isinstance(expected, str):
                    expected = (expected,)
                for source_digest in sorted(expected):
                    if source_digest not in candidates:
                        raise ValueError(f"No archived screenshot matches the SQLite hash for {source}: {source_digest}")
                    source_tar, entry = candidates[source_digest]
                    member = entry["member"]
                    if member not in written:
                        _write_member(tar, member, source_tar.extractfile(member).read())
                        written.add(member)
                    entries.append(entry)
            _write_manifest(tar, entries)
        receipt = verify(archive)
        archive.replace(output)
    return {"archive": str(output), "sha256": receipt["sha256"], "archiveBytes": receipt["archiveBytes"],
            "captureReferences": len(entries), "uniqueImages": len(written)}


def _verify(archive):
    with tarfile.open(archive, "r:") as tar:
        if not all(item.isfile() for item in tar):
            raise ValueError("Screenshot archive contains a non-file member")
        manifest = json.load(tar.extractfile(MANIFEST))
        schema = manifest.get("schema")
        if schema not in (SCHEMA, VERSIONED_SCHEMA) or not isinstance(manifest.get("images"), list) or not manifest["images"]:
            raise ValueError("Unsupported screenshot archive manifest")
        sources = set()
        members = {MANIFEST}
        verified = {}
        for entry in manifest["images"]:
            path = entry["source"]
            member = entry["member"]
            source_key = (path, entry["sourceSha256"]) if schema == VERSIONED_SCHEMA else path
            if (not SOURCE.fullmatch(path) or not HASH.fullmatch(entry["sha256"])
                    or not HASH.fullmatch(entry["sourceSha256"]) or source_key in sources
                    or member != f"images/{entry['sha256']}.webp"):
                raise ValueError(f"Invalid screenshot manifest entry {path}")
            sources.add(source_key)
            members.add(member)
            if member not in verified:
                image = tar.extractfile(member).read()
                verified[member] = (_digest(image), _webp_dimensions(image))
            digest, dimensions = verified[member]
            if digest != entry["sha256"] or dimensions != (entry["width"], entry["height"]):
                raise ValueError(f"Screenshot failed readback for {path}")
        names = tar.getnames()
        if len(names) != len(members) or set(names) != members:
            raise ValueError("Screenshot archive contains unexpected members")
    with archive.open("rb") as file:
        archive_digest = sha256()
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            archive_digest.update(chunk)
    return {"schema": schema, "sha256": archive_digest.hexdigest(), "images": manifest["images"],
            "archiveBytes": archive.stat().st_size}


def extract(archive, receipt, output):
    with tarfile.open(archive, "r:") as tar:
        image = tar.extractfile(receipt["member"]).read()
    if _digest(image) != receipt["sha256"] or _webp_dimensions(image) != (receipt["width"], receipt["height"]):
        raise ValueError("Screenshot no longer matches its SQLite reference")
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(image)
