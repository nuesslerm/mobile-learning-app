from pathlib import Path
import tempfile
import unittest

from fuzzer.path_flow import record, replay
from fuzzer.paths import PathStore


class Fixture:
    def __init__(self):
        self.controls = ["New workspace"]
        self.taps = []

    def assert_visible(self, strategy, selector):
        if strategy != "text" or selector not in self.controls:
            raise ValueError(f"{selector} is missing")

    def tap(self, strategy, selector):
        self.assert_visible(strategy, selector)
        self.taps.append(selector)
        self.controls = {"New workspace": ["Options"], "Options": ["Branch name"]}[selector]

    def observe_for_path(self):
        return {"elements": [{"text": name, "bounds": {"top": 0}} for name in self.controls]}


def checkpoint(screen, text):
    return {"screen": screen, "visible": [{"text": text}]}


class PathTest(unittest.TestCase):
    def test_given_a_saved_segment_when_a_new_fixture_reuses_it_then_only_its_steps_run(self):
        workspace = checkpoint("workspace", "New workspace")
        picker = checkpoint("picker", "Options")
        options = checkpoint("options", "Branch name")
        plan = {
            "start": workspace,
            "steps": [
                {"tap": {"text": "New workspace"}, "arrive": picker},
                {"tap": {"text": "Options"}, "arrive": options},
            ],
        }
        scope = {"fixture": "orcafix", "platform": "android", "feature": "branch name"}
        with tempfile.TemporaryDirectory() as directory:
            store = PathStore(directory)
            capture = record(Fixture(), store, plan=plan, **scope)
            second = Fixture()
            result = replay(second, PathStore(directory), start="workspace", **scope)

            self.assertEqual(second.taps, ["New workspace", "Options"])
            self.assertEqual(result["end"], "options")
            self.assertEqual(capture["steps"][0]["after"], capture["steps"][1]["before"])
            self.assertEqual(len(list((Path(directory) / "observations").iterdir())), 3)
            self.assertFalse(store.candidates(start="workspace", **{**scope, "fixture": "another fixture"}))

    def test_given_the_same_landmarks_when_bounds_change_then_observation_is_reused(self):
        with tempfile.TemporaryDirectory() as directory:
            store = PathStore(directory)
            first = store.observe("android", {"elements": [{"text": "Options", "bounds": {"top": 0}}]})
            after = store.observe("android", {"elements": [{"text": "Options", "bounds": {"top": 20}}]})
            self.assertEqual(after, first)
