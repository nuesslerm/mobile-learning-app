import json
from pathlib import Path
import tempfile
import unittest

from fuzzer.infrastructure.paths import PathStore
from fuzzer.infrastructure.validators import Validation


class Fixture:
    def element(self, strategy, pattern):
        if (strategy, pattern) == ("text", "Branch name"):
            return {"text": "Branch name"}
        return None


def append(path, *events):
    with path.open("a", encoding="utf-8") as file:
        for event in events:
            file.write(json.dumps(event) + "\n")


def exchange(exchange_id, *query):
    return [
        {"kind": "http.request", "method": "GET", "route": "/health",
         "query": list(query), "exchange": exchange_id, "seq": 1},
        {"kind": "http.response", "status": 200, "exchange": exchange_id, "seq": 2},
    ]


def batch(method, timestamp):
    return {"resourceSpans": [{"scopeSpans": [{"spans": [{
        "name": "orca.rpc." + method, "startTimeUnixNano": str(timestamp), "spanId": "fixture",
        "attributes": [{"key": "api.outcome", "value": {"stringValue": "ok"}}],
    }]}]}]}


class ValidationTest(unittest.TestCase):
    def test_given_a_fixture_event_when_checking_once_then_only_current_evidence_can_complete_it(self):
        plan = {
            "sources": {"fixture": "mock.jsonl"}, "runId": "this-run",
            "conditions": {"all": [
                {"visible": {"text": "Branch name"}},
                {"mock": {"source": "fixture", "name": "repo-created"}},
            ]},
        }
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "validate.json"
            path.write_text(json.dumps(plan))
            events = path.with_name("mock.jsonl")
            receipt = {"kind": "mock", "name": "repo-created", "runId": "this-run"}
            append(events, receipt)
            monitor = Validation(path)

            self.assertFalse(monitor.check(Fixture())["met"])

            append(events, receipt)
            result = monitor.check(Fixture())
            self.assertTrue(result["met"])
            self.assertEqual(result, monitor.wait(Fixture()))

    def test_given_stale_and_background_evidence_when_validating_then_only_the_scoped_action_passes(self):
        plan = {
            "sources": {"mimic": "trace.jsonl", "fixture": "mock.jsonl", "orca": "spans.jsonl"},
            "runId": "this-run",
            "timeoutSeconds": 0,
            "conditions": {"all": [
                {"visible": {"text": "Branch name"}},
                {"any": [
                    {"visible": {"text": "Not on screen"}},
                    {"http": {"source": "mimic", "method": "GET", "route": "/health",
                              "status": 200, "queryKey": "format"}},
                ]},
                {"mock": {"source": "fixture", "name": "repo-created"}},
                {"rpc": {"source": "orca", "method": "worktree.create", "outcome": "ok"}},
            ]},
        }
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            spec = root / "validate.json"
            spec.write_text(json.dumps(plan))
            trace, mock, spans = (root / name for name in ("trace.jsonl", "mock.jsonl", "spans.jsonl"))
            append(trace, *exchange("before", "format"))
            append(mock, {"kind": "mock", "name": "repo-created", "runId": "this-run"})
            monitor = Validation(spec)
            append(trace, *exchange("background"))
            append(mock, {"kind": "mock", "name": "repo-created", "runId": "other-run"})
            append(spans, batch("worktree.create", monitor.started_ns - 1))
            old = monitor.wait(Fixture())
            self.assertFalse(old["met"])
            self.assertEqual([item["met"] for item in old["checks"]["children"]], [True, False, False, False])

            append(trace, *exchange("current", "format"))
            append(mock, {"kind": "mock", "name": "repo-created", "runId": "this-run"})
            append(spans, batch("worktree.create", monitor.started_ns + 1))
            new = monitor.wait(Fixture())
            self.assertTrue(new["met"])
            self.assertEqual(new["checks"]["children"][1]["children"][1]["evidence"]["exchange"], "current")
            self.assertEqual(new["commands"], ["worktree.create"])

    def test_given_a_fixture_state_projection_when_the_selected_case_changes_then_the_validator_reports_its_fields(self):
        plan = {
            "sources": {"console": "state.jsonl"},
            "runId": "console-run",
            "timeoutSeconds": 0,
            "conditions": {"all": [
                {"visible": {"text": "Branch name"}},
                {"state": {"source": "console", "projection": "console/1",
                           "before": {"selected": "bundled:2"}, "after": {"selected": "custom:0"}}},
            ]},
        }
        with tempfile.TemporaryDirectory() as directory:
            spec = Path(directory) / "conditions.json"
            spec.write_text(json.dumps(plan))
            monitor = Validation(spec)
            stream = spec.with_name("state.jsonl")
            event = {"kind": "state", "projection": "console/1", "runId": "console-run",
                     "before": {"selected": "bundled:2"}, "after": {"selected": "custom:0", "ignored": "fixture"}}
            append(stream, {**event, "runId": "other-run"})
            self.assertFalse(monitor.wait(Fixture())["met"])

            append(stream, event)
            self.assertTrue(monitor.wait(Fixture())["met"])

            append(stream, {**event, "after": {"selected": "bundled:1", "ignored": "fixture"}})
            result = monitor.wait(Fixture())
            self.assertFalse(result["met"])
            evidence = result["checks"]["children"][1]["evidence"]["after"]
            self.assertEqual(evidence, {"selected": "bundled:1"})

    def test_given_two_verified_paths_when_looking_up_a_command_then_the_shortest_path_wins(self):
        start = {"screen": "workspace", "observation": "a"}
        middle = {"screen": "picker", "observation": "b"}
        end = {"screen": "options", "observation": "c"}
        scope = {"fixture": "orca", "platform": "ios"}
        with tempfile.TemporaryDirectory() as directory:
            store = PathStore(directory)
            action = {"verb": "tap-on", "strategy": "id", "selector": "Options"}
            store.record(**scope, feature="long", steps=[
                {"before": start, "action": action, "after": middle},
                {"before": middle, "action": action, "after": end},
            ], commands=["worktree.create"])
            short = [{"before": start, "action": action, "after": end}]
            store.record(**scope, feature="short", steps=short, commands=["worktree.create"])
            store.record(**scope, feature="unverified", steps=short, commands=["worktree.create"], candidate=True)
            result = store.by_command(**scope, start="workspace", command="worktree.create")
            self.assertEqual([path["feature"] for path in result], ["short", "long"])
