from contextlib import contextmanager
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from fuzzer.infrastructure.driver import DriverError
from functools import partial
from fuzzer.application.feature_test import run_cases as run_feature_cases
from fuzzer.infrastructure.command_trace import CommandTrace
from fuzzer.infrastructure.validators import Validation

from fuzzer.infrastructure.paths import PathStore, read_document
from fuzzer.infrastructure.planner import choose_tap

run_cases = partial(run_feature_cases, validation_factory=Validation, trace_factory=CommandTrace, read_catalog=read_document)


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

    def test_given_a_command_target_when_exploring_then_live_success_stops_and_indexes_the_path(self):
        def frame(envelope, connection, request, method=None):
            return {"kind": "ws.frame", "envelope": envelope, "connection": connection,
                    "request": request, "direction": "c2s" if method else "s2c",
                    **({"method": method} if method else {})}

        def emit(*events):
            with trace.open("a") as out:
                for event in events:
                    out.write(json.dumps(event) + "\n")

        class TracedFixture(Fixture):
            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                if selector == "^New workspace$":
                    emit(frame("conductor.invoke", "a", "1", "fixture.target"),
                         frame("conductor.response.ok", "b", "1"))
                else:
                    emit(frame("conductor.response.ok", "a", "1"))

        @contextmanager
        def attached():
            yield TracedFixture()

        with tempfile.TemporaryDirectory() as directory:
            p = Path(directory) / "catalog.json"
            trace = p.with_name("recording.jsonl")
            emit(frame("conductor.invoke", "stale", "1", "fixture.target"),
                 frame("conductor.response.ok", "stale", "1"))
            p.write_text(json.dumps({"features": {"find command": {
                "fixture": "example", "cases": [{
                    "name": "live command", "goal": "Find the fixture target", "maxActions": 3,
                    "approved": ["New workspace", "Options", "Branch name"],
                    "start": {"screen": "workspace", "visible": [{"text": "New workspace"}]},
                }],
            }}}))
            store = PathStore(directory)
            calls = []
            def choose(goal, controls):
                calls.append(goal)
                return controls[0]
            args = dict(catalog=p, goal="find command", platform="android", url=None,
                        choose=choose, command_trace=trace, find_cmds=["fixture.target"])
            first = run_cases(attached, store, **args)
            self.assertTrue(first["ok"], first)
            self.assertEqual(len(calls), 2)
            self.assertEqual(first["cases"][0]["verification"]["replayedSteps"], 2)
            self.assertEqual(len(store.by_command(fixture="example", platform="android",
                                                 start="workspace", command="fixture.target")), 1)
            second = run_cases(attached, store, **args)
            self.assertTrue(second["ok"], second)
            self.assertEqual(second["cases"][0]["outcome"], "replayed")
            self.assertEqual(len(calls), 2)

    def test_given_a_single_model_timeout_when_selecting_a_control_then_it_retries_the_isolated_request(self):
        with patch("fuzzer.infrastructure.planner.ask", side_effect=[subprocess.TimeoutExpired("opencode", 1), {"choice": 1}]) as ask:
            answer = choose_tap("Expand the options", ["Cancel", "Options"], "fixture-key", timeout=1)
        self.assertEqual(answer, "Options")
        self.assertEqual(ask.call_count, 2)

    def test_given_a_queued_action_when_the_provider_times_out_once_then_the_direct_reply_is_validated(self):
        body = {"choices": [{"message": {"content": '{"choice":1}', "reasoning_content": "ignored"}}]}
        reply = BytesIO(json.dumps(body).encode())
        with patch("fuzzer.infrastructure.planner.http_request.urlopen", side_effect=[TimeoutError(), reply]) as send:
            answer = choose_tap("Expand the options", ["Cancel", "Options"], "fixture-key", direct=True)
        self.assertEqual(answer, "Options")
        self.assertEqual(send.call_count, 2)
        request = send.call_args.args[0]
        payload = json.loads(request.data)
        self.assertEqual(payload["thinking"], {"type": "disabled"})
        self.assertNotIn("tools", payload)
        self.assertEqual(send.call_args.kwargs["timeout"], 8)
