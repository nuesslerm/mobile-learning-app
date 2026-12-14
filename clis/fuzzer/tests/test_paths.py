from pathlib import Path
import tempfile
import unittest

from fuzzer.infrastructure.driver import DriverError
from fuzzer.application.path_flow import record
from fuzzer.application.replay import ReplayError, run as replay
from fuzzer.infrastructure.paths import PathStore, normalize


class Fixture:
    def __init__(self, *, renamed=False):
        self.option = "Advanced options" if renamed else "Options"
        self.controls = ["New workspace"]
        self.taps = []

    def assert_visible(self, strategy, selector):
        if strategy != "text" or selector.strip("^$") not in self.controls:
            raise DriverError("assert-visible", f"{selector} is missing")

    def tap(self, strategy, selector):
        self.assert_visible(strategy, selector)
        self.taps.append(selector)
        self.controls = {"New workspace": [self.option], self.option: ["Branch name"]}[selector.strip("^$")]

    def observe_for_path(self):
        return {"elements": [{"text": name, "bounds": {"top": 0}} for name in self.controls]}


def checkpoint(screen, text):
    return {"screen": screen, "visible": [{"text": text}]}


class PathTest(unittest.TestCase):
    def test_given_a_secure_ios_field_when_saving_a_screen_then_the_field_contains_no_secret(self):
        observation = [
            {"type": "XCUIElementTypeNavigationBar", "AXLabel": "Fixture", "visible": True},
            {"type": "XCUIElementTypeSecureTextField", "AXLabel": "secret-label",
             "AXUniqueId": "secret-id", "AXValue": "secret-value", "visible": True},
        ]
        self.assertEqual(normalize("ios", observation), [
            {"type": "XCUIElementTypeNavigationBar", "AXLabel": "Fixture"},
            {"type": "XCUIElementTypeSecureTextField"},
        ])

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

    def test_given_a_renamed_control_when_replay_is_assisted_then_the_original_segment_survives(self):
        plan = {
            "start": checkpoint("workspace", "New workspace"),
            "steps": [
                {"tap": {"text": "New workspace"}, "arrive": checkpoint("picker", "Options")},
                {"tap": {"text": "Options"}, "arrive": checkpoint("options", "Branch name")},
            ],
        }
        scope = {"fixture": "orca", "platform": "android", "feature": "branch name"}
        with tempfile.TemporaryDirectory() as directory:
            store = PathStore(directory)
            record(Fixture(), store, plan=plan, **scope)
            with self.assertRaises(ReplayError) as failed:
                replay(Fixture(renamed=True), store, start="workspace", **scope)
            self.assertEqual(failed.exception.report["outcome"], "condition-unmet")
            self.assertEqual(failed.exception.report["replayedSteps"], 1)
            self.assertEqual(failed.exception.report["hierarchyReads"], 1)

            recovered = replay(
                Fixture(renamed=True), store, start="workspace", **scope,
                choose=lambda goal, choices: choices[0], approved=("Advanced options", "Filter"),
            )
            self.assertEqual(recovered["outcome"], "passed-with-assistance")
            self.assertEqual(recovered["modelCalls"], 1)
            self.assertEqual(recovered["deviations"][0]["failedAction"]["selector"], "Options")
            original, = store.candidates(start="workspace", **scope)
            self.assertEqual(original["steps"][1]["action"]["selector"], "Options")
            candidate, = [item for item in store.candidates(start="workspace", **scope, include_candidates=True)
                          if item.get("candidate")]
            self.assertEqual(candidate["steps"][1]["action"]["selector"], "^Advanced options$")

    def test_given_a_destination_mismatch_when_recovery_reaches_the_landmark_then_the_candidate_appends_a_step(self):
        class ExtraStep(Fixture):
            def tap(self, strategy, selector):
                if selector.strip("^$") == "Options":
                    self.assert_visible(strategy, selector)
                    self.controls = ["Continue"]
                elif selector.strip("^$") == "Continue":
                    self.assert_visible(strategy, selector)
                    self.controls = ["Branch name"]
                else:
                    super().tap(strategy, selector)

        scope = {"fixture": "orca", "platform": "android", "feature": "branch name"}
        plan = {
            "start": checkpoint("workspace", "New workspace"),
            "steps": [
                {"tap": {"text": "New workspace"}, "arrive": checkpoint("picker", "Options")},
                {"tap": {"text": "Options"}, "arrive": checkpoint("options", "Branch name")},
            ],
        }
        with tempfile.TemporaryDirectory() as directory:
            store = PathStore(directory)
            record(Fixture(), store, plan=plan, **scope)
            result = replay(ExtraStep(), store, start="workspace", **scope,
                            choose=lambda goal, choices: choices[0], approved=("Continue",))
            self.assertEqual(result["outcome"], "passed-with-assistance")
            self.assertEqual(len(result["deviations"]), 1)
            saved = store.candidates(start="workspace", **scope, include_candidates=True)
            self.assertEqual(len(saved[0]["steps"]), 2)
            self.assertEqual(len(saved[1]["steps"]), 3)
            self.assertEqual(saved[1]["steps"][1]["after"], saved[1]["steps"][2]["before"])

    def test_given_the_same_landmarks_when_bounds_change_then_observation_is_reused(self):
        with tempfile.TemporaryDirectory() as directory:
            store = PathStore(directory)
            first = store.observe("android", {"elements": [{"text": "Options", "bounds": {"top": 0}}]})
            after = store.observe("android", {"elements": [{"text": "Options", "bounds": {"top": 20}}]})
            self.assertEqual(after, first)
