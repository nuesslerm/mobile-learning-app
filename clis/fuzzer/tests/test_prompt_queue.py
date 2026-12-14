from contextlib import contextmanager
import json
from pathlib import Path
import tempfile
from threading import Event, Thread
import unittest
from unittest.mock import patch

from fuzzer.infrastructure.driver import HarnessDriver
from fuzzer.infrastructure.prompt_queue import _Jobs, _work, request, serve


class PromptQueueTest(unittest.TestCase):
    def test_given_queued_message_actions_when_dismissing_then_no_row_action_is_pressed(self):
        driver = HarnessDriver("wf", "ios", "fixture", ios_driver="appium")
        tree = [
            {"type": "XCUIElementTypeApplication", "visible": True,
             "frame": {"x": 0, "y": 0, "width": 428, "height": 926}},
            {"AXLabel": "Sheet Grabber", "visible": True, "enabled": True,
             "frame": {"x": 165, "y": 775, "width": 98, "height": 24}},
            {"AXLabel": "Queued message actions for: fixture text", "visible": True},
        ]
        with patch.object(driver, "_run") as call:
            self.assertEqual(driver.dismiss_sheet(tree), "sheet-backdrop")
        call.assert_called_once_with("tap-on", "--point", "214,388")

    def test_given_fixture_text_when_the_fuzzer_composes_then_it_types_only_the_supplied_text_once(self):
        class Fixture:
            typed = []

            def observe_for_path(self):
                return [
                    {"type": "XCUIElementTypeStaticText", "AXLabel": "Fixture", "visible": True, "enabled": True},
                    {"type": "XCUIElementTypeTextView", "visible": True, "enabled": True,
                     "frame": {"width": 100, "height": 20}, "AXValue": self.typed[-1][1] if self.typed else ""},
                ]

            def compose_fixture(self, anchor, text):
                self.typed.append((anchor, text))
                return "fixture-composer"

        jobs = _Jobs(None)
        jobs.accept({"op": "add", "goal": "Compose exactly the test input", "expectText": "test input",
                     "compose": {"anchor": "Fixture", "text": "test input"}})
        fixture = Fixture()
        actions = []
        result = _work(fixture, lambda goal, choices: choices[0], [], 2, jobs, jobs.pending.get_nowait(),
                       lambda event, **fields: actions.append(fields) if event == "action" else None)
        self.assertEqual((result["outcome"], result["actions"]), ("passed", 1))
        self.assertEqual(fixture.typed, [("Fixture", "test input")])
        self.assertEqual(actions[0]["inputMethod"], "fixture-composer")
        self.assertNotIn("test input", str(actions))

    def test_given_fixture_anchor_when_the_tree_changes_then_the_model_discovers_controls_inside_it(self):
        def row(label, kind="XCUIElementTypeButton"):
            return {"AXLabel": label, "type": kind, "visible": True, "enabled": True}

        class Fixture:
            inside = False

            def observe_for_path(self):
                if not self.inside:
                    return [row("Open fixture"), row("Private workspace")]
                return [row("Fixture marker", "XCUIElementTypeStaticText"), row("Inspect history"),
                        row("Archive workspace"), row("Hidden value", "XCUIElementTypeSecureTextField")]

            def tap(self, strategy, selector):
                self.inside = True

        calls = []

        def choose(prompt, choices):
            calls.append((prompt, choices))
            return next((choice for choice in choices if choice.startswith("Tap ")), "Stop with goal unmet")

        jobs = _Jobs(None)
        jobs.accept({"op": "add", "goal": "Explore the fixture history"})
        result = _work(Fixture(), choose, ["Open fixture"], 2, jobs, jobs.pending.get_nowait(),
                       lambda *_, **fields: None, min_actions=2, fixture_anchors=["Fixture marker"])
        self.assertEqual((result["reason"], result["path"]), ("action-limit", ["Open fixture", "Inspect history"]))
        self.assertNotIn("Private workspace", calls[0][0])
        self.assertIn("Fixture marker", calls[1][0])
        self.assertIn("Archive workspace", calls[1][0])
        self.assertNotIn("Hidden value", calls[1][0])
        self.assertIn("Tap Inspect history", calls[1][1])
        self.assertNotIn("Tap Archive workspace", calls[1][1])

    def test_given_an_app_scope_when_a_sheet_hides_the_fixture_marker_then_the_model_can_continue(self):
        class Fixture:
            def observe_for_path(self):
                return [{"type": kind, "AXLabel": label, "visible": True, "enabled": True}
                        for kind, label in [
                            ("XCUIElementTypeApplication", "Fixture App"),
                            ("XCUIElementTypeButton", "Close"),
                            ("XCUIElementTypeButton", "Open workspace elsewhere"),
                            ("XCUIElementTypeButton", "Create PR"),
                        ]]

            def tap(self, strategy, selector):
                self.selected = selector

        calls = []

        def choose(prompt, choices):
            calls.append((prompt, choices))
            return "Tap Close" if "Tap Close" in choices else "Stop with goal unmet"

        jobs = _Jobs(None)
        jobs.accept({"op": "add", "goal": "Explore the fixture sheet"})
        fixture = Fixture()
        _work(fixture, choose, ["Open workspace fixture"], 1, jobs, jobs.pending.get_nowait(),
              lambda *_, **fields: None, ios_app_tree="Fixture App")
        self.assertEqual(fixture.selected, "^Close$")
        self.assertIn("accessibilityTree", calls[0][0])
        self.assertNotIn("Tap Create PR", calls[0][1])
        self.assertNotIn("Tap Open workspace elsewhere", calls[0][1])

    def test_given_a_prose_command_goal_when_the_model_finds_a_receipt_then_completion_verifies_it(self):
        with tempfile.TemporaryDirectory() as directory:
            trace = Path(directory) / "trace.jsonl"

            class Fixture:
                def observe_for_path(self):
                    return {"elements": [{"text": "Files"}]}

                def tap(self, strategy, selector):
                    receipt = {"kind": "ws.frame", "connection": "c1", "request": "r1"}
                    trace.write_text("\n".join(map(json.dumps, [
                        {**receipt, "envelope": "conductor.invoke", "direction": "c2s", "method": "get_file_metadata"},
                        {**receipt, "envelope": "conductor.response.ok", "direction": "s2c"},
                    ])) + "\n")

            jobs = _Jobs(trace)
            jobs.accept({"op": "add", "goal": "Find the source of get_file_metadata"})
            job = jobs.pending.get_nowait()

            receipt_option = "Finish with successful command get_file_metadata"

            def choose(goal, choices):
                if receipt_option not in choices:
                    self.assertNotIn("Stop with goal unmet", choices)
                    self.assertNotIn("Finish with visible label Files", choices)
                return receipt_option if receipt_option in choices else "Tap Files"

            result = _work(Fixture(), choose, ["Files"], 2, jobs, job, lambda *_, **fields: None, min_actions=2)
            self.assertEqual((result["outcome"], result["actions"]), ("passed", 1))
            self.assertEqual(result["evidence"], {"command": "get_file_metadata", "connection": "c1", "request": "r1"})
            stale = _work(Fixture(), lambda *_: receipt_option, ["Files"], 2, jobs, job, lambda *_, **fields: None)
            self.assertEqual((stale["outcome"], stale["reason"]), ("condition-unmet", "planner-error"))
            self.assertIn("must cite", stale["error"])
            stopped = _work(Fixture(), lambda *_: "Stop with goal unmet",
                            ["Files"], 2, jobs, job, lambda *_, **fields: None)
            self.assertEqual((stopped["reason"], stopped["path"], stopped["visibleControls"]),
                             ("planner-stopped", [], ("Files",)))

    def test_given_a_running_goal_when_a_prompt_arrives_then_the_fixture_continues_and_steers(self):
        started = Event()
        first_choice = Event()
        release_choice = Event()
        model_goals = []
        attached = []
        taps = []

        class Fixture:
            label = "Open workspace"

            def observe_for_path(self):
                return {"elements": [{"text": self.label}]}

            def tap(self, strategy, selector):
                self.label = {
                    "^Open workspace$": "Open history",
                    "^Open history$": "Back",
                    "^Back$": "Open workspace",
                }[selector]
                taps.append(selector)
                if selector == "^Open workspace$":
                    with trace.open("a") as out:
                        print(json.dumps({"kind": "http.response"}), file=out)

        @contextmanager
        def attach():
            attached.append(True)
            yield Fixture()

        def choose(prompt, choices):
            model_goals.append(prompt)
            if len(model_goals) == 1:
                first_choice.set()
                if not release_choice.wait(3):
                    raise AssertionError("Timed out waiting for the queued prompts")
            return choices[0]

        with tempfile.TemporaryDirectory(prefix="fuzz-q-", dir="/tmp") as directory:
            endpoint = Path(directory) / "q.sock"
            events = endpoint.with_name("events.jsonl")
            trace = endpoint.with_name("trace.jsonl")
            results = []
            worker = Thread(target=lambda: results.append(serve(
                endpoint, events, attach, choose,
                approved=["Open workspace", "Open history", "Back"], platform="android",
                command_trace=trace,
                ready=started,
            )), daemon=True)
            worker.start()
            self.assertTrue(started.wait(3))
            try:
                first = request(endpoint, {"op": "add", "goal": "Open saved history", "expectText": "Back"})
                self.assertTrue(first_choice.wait(3))
                note = request(endpoint, {"op": "steer", "note": "Prefer saved history"})
                second = request(endpoint, {"op": "add", "goal": "Return to Workspaces", "expectText": "Open workspace"})
                self.assertEqual(note["job"], first["job"])
                self.assertNotEqual(second["job"], first["job"])
                request(endpoint, {"op": "stop"})
            finally:
                release_choice.set()
                worker.join(8)
            self.assertFalse(worker.is_alive())
            self.assertEqual(len(attached), 1)
            self.assertEqual(taps, ["^Open workspace$", "^Open history$", "^Back$"])
            self.assertIn("Prefer saved history", model_goals[1])
            self.assertIn('"httpResponses": 1', model_goals[1])
            rows = [json.loads(line) for line in events.read_text().splitlines()]
            self.assertEqual([row["outcome"] for row in rows if row["event"] == "finished"], ["passed", "passed"])
            actions = [row for row in rows if row["event"] == "action"]
            self.assertEqual([row["selector"]["text"] for row in actions], taps)
            for row in actions:
                screen = json.loads((events.parent / row["screenTree"]).read_text())
                self.assertEqual(row["screen"], row["observation"])
                self.assertEqual(screen["elements"][0]["text"], row["control"])
            self.assertEqual(results, [{"processed": 2}])
