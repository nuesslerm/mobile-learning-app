import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CLIS = Path(__file__).resolve().parents[2]


def ui(*words: str) -> tuple[int, dict]:
    ran = subprocess.run([sys.executable, "-B", "-m", "ui", "--wf", "wf-not-called", *words], cwd=CLIS, capture_output=True,
                         text=True, env={**os.environ, "PYTHONPATH": str(CLIS)}, timeout=60, check=False)
    return ran.returncode, json.loads(ran.stdout)


class CommandTests(unittest.TestCase):
    def test_given_an_unknown_verb_of_a_group_when_called_then_the_error_names_it_and_the_known_ones(self) -> None:
        # Given a group and a word it does not have
        # When the caller runs it
        status, report = ui("fuzz", "probee")

        # Then one JSON object names the whole verb and what the caller can use
        self.assertEqual(status, 2)
        self.assertIn("'fuzz probee'", report["error"])
        self.assertIn("'fuzz probe'", report["error"])

    def test_given_crawl_has_verbs_when_it_is_called_with_flags_then_the_walk_itself_answers(self) -> None:
        # Given `crawl` is both a verb and a group of verbs
        with tempfile.TemporaryDirectory() as directory:
            # When it gets flags first, and then a verb of the group first
            _, walk = ui("crawl", "--platform", "browser", "--store", directory, "--fixture", "none",
                         "--catalog", f"{directory}/none.json", "--build", "1")
            _, dataset = ui("crawl", "dataset", "archive", "--store", directory, "--out", f"{directory}/out.tar")

        # Then each call is answered by what it names
        self.assertEqual(walk["schema"], "fuzzer-crawl/1")
        self.assertEqual(dataset["schema"], "fuzzer-dataset/1")


if __name__ == "__main__":
    unittest.main()
