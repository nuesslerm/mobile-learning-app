from contextlib import contextmanager
import json
from pathlib import Path
import tempfile
import unittest

from fuzzer.driver import DriverError
from fuzzer.feature_test import run_cases
from fuzzer.paths import PathStore


class Fixture:
    def __init__(self):
        self.labels = ["New workspace", "Quick options"]

    def element(self, strategy, selector):
        label = selector.strip("^$")
        return {"text": label} if strategy == "text" and label in self.labels else None

    def assert_visible(self, strategy, selector):
        value = self.element(strategy, selector)
        if value is None:
            raise DriverError("assert-visible", f"Missing {selector}")
        return {"value": value}

    def observe_for_path(self):
        return {"elements": [{"text": label} for label in self.labels]}

    def tap(self, strategy, selector):
        self.assert_visible(strategy, selector)
        self.labels = {
            "New workspace": ["Options"],
            "Options": ["Branch name", "Picker route"],
            "Quick options": ["Branch name", "Shortcut route"],
        }[selector.strip("^$")]


@contextmanager
def open_fixture():
    yield Fixture()


class FeatureTest(unittest.TestCase):
    def test_given_uncovered_cases_when_testing_the_feature_then_verified_routes_replace_model_calls(self):
        cases = []
        for name, entry, route, choices in [
            ("picker", "New workspace", "Picker route", ["New workspace", "Options"]),
            ("shortcut", "Quick options", "Shortcut route", ["Quick options"]),
        ]:
            cases.append({"name": name, "goal": f"Open {name} options", "approved": choices,
                          "start": {"screen": "workspace", "visible": [{"text": entry}]},
                          "end": {"screen": "options", "visible": [{"text": "Branch name"}, {"text": route}]}})
        calls = []

        def choose(goal, controls):
            calls.append(goal)
            return controls[0]

        with tempfile.TemporaryDirectory() as directory:
            p = Path(directory) / "catalog.json"
            p.write_text(json.dumps({"features": {"worktree options": {"fixture": "example", "cases": cases}}}))
            store = PathStore(directory)
            scope = {"catalog": p, "goal": "worktree options", "platform": "android", "url": None}
            first = run_cases(open_fixture, store, **scope, choose=choose)
            self.assertTrue(first["ok"], first)
            self.assertEqual([case["outcome"] for case in first["cases"]], ["passed-with-assistance"] * 2)
            self.assertEqual([case["generationModelCalls"] for case in first["cases"]], [2, 1])

            second = run_cases(open_fixture, store, **scope, choose=choose)
            self.assertTrue(second["ok"], second)
            self.assertEqual([case["outcome"] for case in second["cases"]], ["replayed"] * 2)
            self.assertEqual(len(calls), 3)
