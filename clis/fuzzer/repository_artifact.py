"""Read verified screenshot archives from GitHub Actions artifacts."""

from contextlib import contextmanager
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import tempfile
import zipfile


REPOSITORY = re.compile(r"[A-Za-z0-9._-]+/[A-Za-z0-9._-]+\Z")
ARTIFACT_ID = re.compile(r"[0-9]+\Z")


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
