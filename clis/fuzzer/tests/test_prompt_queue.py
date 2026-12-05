from contextlib import contextmanager
import json
from pathlib import Path
import tempfile
from threading import Event, Thread
import unittest

from fuzzer.driver import DriverError
from fuzzer.prompt_queue import _Jobs, _work, request, serve


class PromptQueueTest(unittest.TestCase):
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
                return receipt_option if receipt_option in choices else "Tap Files"

            result = _work(Fixture(), choose, ["Files"], 2, jobs, job, lambda *_, **fields: None, min_actions=2)
            self.assertEqual((result["outcome"], result["actions"]), ("passed", 1))
            self.assertEqual(result["evidence"], {"command": "get_file_metadata", "connection": "c1", "request": "r1"})
            with self.assertRaisesRegex(DriverError, "must cite"):
                _work(Fixture(), lambda *_: receipt_option,
                      ["Files"], 2, jobs, job, lambda *_, **fields: None)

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
                approved=["Open workspace", "Open history", "Back"],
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
            self.assertEqual(results, [{"processed": 2}])
