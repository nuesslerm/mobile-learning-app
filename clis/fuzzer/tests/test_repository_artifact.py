from contextlib import chdir
from pathlib import Path
import subprocess
import tempfile
import unittest

from fuzzer.repository_artifact import stage


class RepositoryArtifactTest(unittest.TestCase):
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
