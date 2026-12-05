from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from fuzzer.driver import DriverError
from fuzzer.feature_test import run_cases
from fuzzer.paths import PathStore
from fuzzer.planner import choose_tap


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
                          "validate": "success.json",
                          "start": {"screen": "workspace", "visible": [{"text": entry}]},
                          "end": {"screen": "options", "visible": [{"text": "Branch name"}, {"text": route}]}})
        calls = []

        def choose(goal, controls):
            calls.append(goal)
            return controls[0]

        with tempfile.TemporaryDirectory() as directory:
            p = Path(directory) / "catalog.json"
            p.write_text(json.dumps({"features": {"worktree options": {"fixture": "example", "cases": cases}}}))
            p.with_name("success.json").write_text(json.dumps({"conditions": {"visible": {"text": "Branch name"}}}))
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
            self.assertTrue(all(case["validation"]["met"] for case in second["cases"]))

    def test_given_a_single_model_timeout_when_selecting_a_control_then_it_retries_the_isolated_request(self):
        with patch("fuzzer.planner.ask", side_effect=[subprocess.TimeoutExpired("opencode", 1), {"choice": 1}]) as ask:
            answer = choose_tap("Expand the options", ["Cancel", "Options"], "fixture-key", timeout=1)
        self.assertEqual(answer, "Options")
        self.assertEqual(ask.call_count, 2)
