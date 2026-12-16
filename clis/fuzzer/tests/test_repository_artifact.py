from contextlib import chdir
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from fuzzer.infrastructure.repository_artifact import stage


class RepositoryArtifactTest(unittest.TestCase):
    def test_given_a_slow_archive_upload_when_staged_then_git_can_finish_the_transfer(self):
        compressed_index_bytes = 36 * 1024 * 1024
        screenshot_archive_bytes = 216 * 1024 * 1024
        revision = "a" * 40
        transfer_seconds = (compressed_index_bytes + screenshot_archive_bytes) / (256 * 1024)

        def git(command, *, timeout, **kwargs):
            operation = command[1]
            if operation == "push" and timeout < transfer_seconds:
                raise subprocess.TimeoutExpired(command, timeout)
            output = {"show": "2026-01-01T00:00:00Z", "hash-object": "b" * 40,
                      "write-tree": "c" * 40, "commit-tree": "d" * 40}
            return subprocess.CompletedProcess(command, 0, output.get(operation, ""), "")

        with tempfile.TemporaryDirectory() as working:
            evidence = Path(working)
            for name in ("screenshots.tar", "crawl.sqlite.gz", "fixtures.tar", "probe.json", "SHA256SUMS"):
                (evidence / name).touch()
            for name, size in (("screenshots.tar", screenshot_archive_bytes),
                               ("crawl.sqlite.gz", compressed_index_bytes)):
                with (evidence / name).open("wb") as file:
                    file.truncate(size)

            with (patch("fuzzer.infrastructure.repository_artifact.subprocess.run", side_effect=git),
                  patch("fuzzer.infrastructure.repository_artifact.MAX_STAGE_BLOB_BYTES", screenshot_archive_bytes),
                  patch("fuzzer.infrastructure.repository_artifact.MAX_STAGE_PUSH_BYTES", screenshot_archive_bytes + compressed_index_bytes, create=True)):
                self.assertEqual(stage(evidence, revision)["ref"], f"refs/wf/fuzzer-evidence/{revision}")

    def test_given_a_busy_shared_state_when_staging_crawl_evidence_then_its_own_ref_is_immutable(self):
        with tempfile.TemporaryDirectory() as working:
            root = Path(working)
            remote = root / "remote.git"
            repo = root / "repo"
            evidence = root / "evidence"
            remote.mkdir()
            repo.mkdir()
            evidence.mkdir()

            def git(*args, cwd=repo):
                return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True).stdout

            git("init", "--bare", cwd=remote)
            git("init")
            git("config", "user.name", "Fixture")
            git("config", "user.email", "fixture@example.test")
            git("config", "commit.gpgsign", "false")
            git("remote", "add", "origin", str(remote))
            git("commit", "--allow-empty", "-m", "Fixture source")
            revision = git("rev-parse", "HEAD").decode().strip()
            git("push", "origin", "HEAD:refs/wf/state")
            files = ("screenshots.tar", "crawl.sqlite.gz", "fixtures.tar", "probe.json", "SHA256SUMS")
            for name in files:
                (evidence / name).write_bytes(name.encode())

            with chdir(repo):
                first = stage(evidence, revision)
                git("commit", "--allow-empty", "-m", "Update shared state")
                git("push", "origin", "HEAD:refs/wf/state")
                self.assertEqual(stage(evidence, revision), first)
                (evidence / "screenshots.tar").write_bytes(b"Changed archive")
                with self.assertRaises(ValueError):
                    stage(evidence, revision)

            self.assertEqual(first["ref"], f"refs/wf/fuzzer-evidence/{revision}")
            self.assertEqual(first["files"], list(files))
            self.assertEqual(git("rev-parse", "refs/wf/state", cwd=remote), git("rev-parse", "HEAD"))
            for name in files:
                path = f"{first['ref']}:fuzzer/evidence/{revision}/{name}"
                self.assertEqual(git("show", path, cwd=remote), name.encode())

    def test_given_an_interrupted_archive_upload_when_staged_again_then_it_resumes_and_publishes_all_bytes(self):
        with tempfile.TemporaryDirectory() as working:
            repo = Path(working)
            remote = repo / "remote.git"
            evidence = repo / "evidence"
            evidence.mkdir()

            def git(*args):
                return subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True).stdout

            git("init", "--bare", str(remote))
            git("init")
            git("-c", "commit.gpgsign=false", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.test",
                "commit", "--allow-empty", "-m", "Fixture source")
            git("remote", "add", "origin", str(remote))
            revision = git("rev-parse", "HEAD").decode().strip()
            original = b"abcdefghijklmnopqrstuvwxyz0123456789"
            (evidence / "screenshots.tar").write_bytes(original)
            for name in ("crawl.sqlite.gz", "fixtures.tar", "probe.json", "SHA256SUMS"):
                (evidence / name).write_bytes(b"fixture")

            final_ref = f"refs/wf/fuzzer-evidence/{revision}"
            run = subprocess.run
            pushes = []

            def interrupt(command, **kwargs):
                if command[1] == "push":
                    pushes.append(command[-1])
                    if len(pushes) == 2:
                        return subprocess.CompletedProcess(command, 1, "", "Connection closed")
                return run(command, **kwargs)

            with (chdir(repo), patch("fuzzer.infrastructure.repository_artifact.MAX_STAGE_BLOB_BYTES", 16),
                  patch("fuzzer.infrastructure.repository_artifact.MAX_STAGE_PUSH_BYTES", 20, create=True),
                  patch("fuzzer.infrastructure.repository_artifact.subprocess.run", side_effect=interrupt)):
                with self.assertRaisesRegex(ValueError, "Connection closed"):
                    stage(evidence, revision)
                self.assertEqual(git("--git-dir", str(remote), "for-each-ref", final_ref), b"")
                first_commit, transfer_ref = pushes[0].split(":")
                self.assertEqual(git("--git-dir", str(remote), "rev-parse", transfer_ref).decode().strip(), first_commit)
                staged = git("--git-dir", str(remote), "ls-tree", "-r", "-l", transfer_ref).splitlines()
                self.assertEqual([int(line.split()[3]) for line in staged], [16])
                receipt = stage(evidence, revision)
                self.assertEqual(stage(evidence, revision), receipt)

            self.assertEqual(pushes.count(pushes[0]), 1)
            self.assertEqual(sum(push.endswith(":" + final_ref) for push in pushes), 1)
            self.assertNotIn("screenshots.tar", receipt["files"])
            parts = [name for name in receipt["files"] if name.startswith("screenshots.tar.part-")]
            self.assertEqual(parts, [f"screenshots.tar.part-{index:06d}" for index in range(3)])
            prefix = f"{receipt['ref']}:fuzzer/evidence/{revision}/"
            staged = [git("--git-dir", str(remote), "show", prefix + name) for name in parts]
            self.assertEqual([len(part) for part in staged], [16, 16, 4])
            self.assertEqual(b"".join(staged), original)
            self.assertEqual((evidence / "screenshots.tar").read_bytes(), original)
