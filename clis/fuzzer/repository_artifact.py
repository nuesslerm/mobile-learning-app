"""Stage and read verified screenshot archives for GitHub Actions."""

from contextlib import contextmanager
from math import ceil
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import tempfile
import zipfile


REPOSITORY = re.compile(r"[A-Za-z0-9._-]+/[A-Za-z0-9._-]+\Z")
ARTIFACT_ID = re.compile(r"[0-9]+\Z")
REVISION = re.compile(r"[0-9a-f]{40}\Z")
MAX_STAGE_BLOB_BYTES = 90 * 1024 * 1024
GIT_TIMEOUT_SECONDS = 900
EVIDENCE_UPLOAD_BYTES_PER_SECOND = 256 * 1024


def stage_files(directory, names, scratch_part):
    for name in names:
        path = directory / name
        if path.stat().st_size <= MAX_STAGE_BLOB_BYTES:
            yield name, path
            continue
        with path.open("rb") as source:
            chunks = iter(lambda: source.read(MAX_STAGE_BLOB_BYTES), b"")
            for index, chunk in enumerate(chunks):
                scratch_part.write_bytes(chunk)
                yield f"{name}.part-{index:06d}", scratch_part


def stage(directory, revision):
    if not REVISION.fullmatch(revision):
        raise ValueError("Provide the full 40-character evidence revision")
    sqlite = "crawl.sqlite.gz" if (directory / "crawl.sqlite.gz").is_file() else "crawl.sqlite"
    files = ("screenshots.tar", sqlite, "fixtures.tar", "probe.json", "SHA256SUMS")
    for name in files:
        if not (directory / name).is_file():
            raise ValueError(f"Missing evidence file {name}")
    staged_bytes = sum((directory / name).stat().st_size for name in files)
    push_timeout = max(GIT_TIMEOUT_SECONDS, 120 + ceil(staged_bytes / EVIDENCE_UPLOAD_BYTES_PER_SECOND))

    def git(*args, timeout=GIT_TIMEOUT_SECONDS):
        try:
            result = subprocess.run(["git", *args], env=env, capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            raise ValueError(f"Git {args[0]} timed out while staging evidence") from error
        if result.returncode:
            raise ValueError(result.stderr.strip() or f"Git {args[0]} failed")
        return result.stdout.strip()

    with tempfile.TemporaryDirectory() as working:
        scratch = Path(working)
        env = {**os.environ, "GIT_INDEX_FILE": str(scratch / "index"), "GIT_TERMINAL_PROMPT": "0",
               "GIT_AUTHOR_NAME": "wf fuzzer", "GIT_AUTHOR_EMAIL": "wf-fuzzer@users.noreply.github.com",
               "GIT_COMMITTER_NAME": "wf fuzzer", "GIT_COMMITTER_EMAIL": "wf-fuzzer@users.noreply.github.com"}
        date = git("show", "-s", "--format=%aI", revision)
        env.update(GIT_AUTHOR_DATE=date, GIT_COMMITTER_DATE=date)
        staged = []
        for name, path in stage_files(directory, files, scratch / "part"):
            blob = git("hash-object", "-w", "--no-filters", "--", str(path))
            git("update-index", "--add", "--cacheinfo", f"100644,{blob},fuzzer/evidence/{revision}/{name}")
            staged.append(name)
        commit = git("commit-tree", git("write-tree"), "-m", f"Fuzzer evidence for {revision}")
        ref = f"refs/wf/fuzzer-evidence/{revision}"
        git("push", "origin", f"{commit}:{ref}", timeout=push_timeout)
    return {"ref": ref, "commit": commit, "revision": revision, "files": staged}


def locator(repository, artifact_id):
    if not REPOSITORY.fullmatch(repository) or not ARTIFACT_ID.fullmatch(artifact_id):
        raise ValueError("Provide a repository owner/name and a numeric GitHub artifact ID")
    return f"github:{repository}:{artifact_id}"


@contextmanager
def download(location):
    scheme, repository, artifact_id = location.split(":", 2)
    if scheme != "github" or locator(repository, artifact_id) != location:
        raise ValueError("Unsupported screenshot artifact locator")
    with tempfile.TemporaryDirectory() as root:
        archive_zip = Path(root) / "artifact.zip"
        archive = Path(root) / "screenshots.tar"
        with archive_zip.open("wb") as file:
            try:
                reply = subprocess.run(
                    ["gh", "api", f"repos/{repository}/actions/artifacts/{artifact_id}/zip"],
                    stdout=file, stderr=subprocess.PIPE, timeout=300, check=False,
                )
            except subprocess.TimeoutExpired as error:
                raise ValueError("Downloading the GitHub screenshot artifact timed out") from error
        if reply.returncode:
            raise ValueError(reply.stderr.decode(errors="replace").strip() or "GitHub artifact download failed")
        try:
            with zipfile.ZipFile(archive_zip) as zipped:
                candidates = [name for name in zipped.namelist() if PurePosixPath(name).name == archive.name]
                if len(candidates) != 1:
                    raise ValueError("The GitHub artifact must contain exactly one screenshots.tar")
                with zipped.open(candidates[0]) as source, archive.open("wb") as target:
                    shutil.copyfileobj(source, target)
        except zipfile.BadZipFile as error:
            raise ValueError("The GitHub artifact is not a valid ZIP file") from error
        yield archive
