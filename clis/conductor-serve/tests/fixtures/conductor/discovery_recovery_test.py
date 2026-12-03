import importlib.util
import io
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import agent_journey

spec = importlib.util.spec_from_file_location("desktop", Path(__file__).with_name("chat-window-replay.py"))
desktop = importlib.util.module_from_spec(spec)
spec.loader.exec_module(desktop)


class DiscoveryRecoveryTest(unittest.TestCase):
    def test_planner_continues_after_rejection_on_a_restored_screen(self):
        self.check_recovery(
            '- button "Settings" [ref=e1]',
            '\n'.join(('- button "Sync" [ref=e2]', '- button "Back" [ref=e3]', '- button "Appearance" [ref=e4]')),
            {"e3": "button Back", "e4": "button Appearance"},
            {"tap": "e4"},
            "button Sync", "button Appearance",
        )

    def test_saved_escape_remains_available_after_a_picker_option_is_rejected(self):
        for planner_rejects_recovery in (False, True):
            with self.subTest(planner_rejects_recovery=planner_rejects_recovery):
                self.check_recovery(
                    '- button "Search" [ref=e1]',
                    '\n'.join(('- listbox [ref=e5]', '  - option "First" [ref=e2]', '  - option "Second" [ref=e3]')),
                    {"e3": "option Second", "escape": "press Escape"},
                    {"press": "Escape"},
                    "option First", "press Escape",
                    known_escape=True,
                    planner_rejects_recovery=planner_rejects_recovery,
                )

    def check_recovery(self, home, restored, choices, recovery, rejected, target, *,
                       known_escape=False, planner_rejects_recovery=False):
        # Given a saved route whose first exploration control will reject the tap.
        destination = '- heading "After recovery" [ref=e6]'
        start = agent_journey.checkpoint_screen(home)[0]
        end = agent_journey.checkpoint_screen(restored)[0]
        attempt = {
            "attempt": "recovery",
            "driver": "agent",
            "flow": "workspace-navigation",
            "goal": "Explore the fixture",
            "baseline": "workspace-chat.lua",
            "discovery": {"coverage": "prior.json", "seconds": 10, "previousFlows": [],
                          "checkpointRoute": [{"screen": start, "target": agent_journey.checkpoint_screen(home)[1]["e1"], "nextScreen": end}]},
        }
        screen = home
        inputs = []
        attempted = []
        decision_count = 0

        def respond(request, timeout):
            nonlocal screen
            data = json.loads(request.data)
            method = data["method"]
            params = data["args"]
            if method == "snapshot":
                result = {"yaml": screen}
            elif method == "tap":
                ref = params["ref"]
                attempted.append(ref)
                if ref == "e2":
                    return io.BytesIO(b'{"ok":false}')
                self.assertIn(ref, {"e1", "e4"}, f"Unexpected tap on {ref}")
                screen = {"e1": restored, "e4": destination}[ref]
                inputs.append({"kind": "tap", "ref": ref})
                result = {}
            elif method == "press":
                self.assertEqual(params["key"], "Escape")
                screen = destination
                attempted.append("Escape")
                inputs.append({"kind": "press", "key": "Escape"})
                result = {}
            elif method == "recordStop":
                result = {"video": {"bytes": 1}}
            else:
                result = {}
            return io.BytesIO(json.dumps({"ok": True, "result": result}).encode())

        def choose(snapshot, history, timeout, context):
            nonlocal decision_count
            decision_count += 1
            if decision_count == 1:
                return {"tap": "e2"}
            self.assertEqual(context["choices"], choices)
            if planner_rejects_recovery:
                raise agent_journey.InvalidDecision("Unable to select a recovery control")
            return recovery

        # When the browser rejects Sync, then the live choices allow a different branch.
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            task_path = root / "task.json"
            task_path.write_text(json.dumps(attempt))
            if known_escape:
                desktop.save_coverage(root / "prior.json", {end: {"press Escape": {start: {}}}})
            out = root / "report"
            args = SimpleNamespace(task=task_path, out=out, daemon_url="http://127.0.0.1:1",
                                   cdp_endpoint="http://127.0.0.1:2")
            with (patch.object(agent_journey, "build_opener", return_value=SimpleNamespace(open=respond)),
                  patch.object(agent_journey, "next_action", side_effect=choose)):
                agent_journey.journey(args)
            report = json.loads((out / "report.json").read_text())
            trace = out / "run.inputs.jsonl"
            trace.write_text("".join(json.dumps(action) + "\n" for action in inputs))
            self.assertEqual(desktop.verify_agent_inputs(report, trace, attempt), 1)
            self.assertEqual(report["failedInputs"], [{"screen": end, "target": rejected}])
            self.assertEqual(report["actions"][0]["target"], target)
            if planner_rejects_recovery:
                self.assertEqual(report["actions"][0]["selection"], "invalid-decision-fallback")
            self.assertEqual(report["stop"], "reset")
            self.assertEqual(attempted, ["e1", "e2", next(iter(recovery.values()))])


    def test_live_capture_separates_pending_from_unanswered_requests(self):
        from recording_progress import CaptureProgress

        # Given two sockets with the same request label and a reply that is still being written.
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "trace.jsonl"
            def frame(direction, envelope, connection):
                return json.dumps({"kind": "ws.frame", "connection": connection, "request": "r1",
                                   "direction": direction, "envelope": envelope, "method": "get_db_uri"})

            path.write_text(frame("c2s", "conductor.invoke", "c1") + "\n"
                            + frame("c2s", "conductor.invoke", "c2") + "\n"
                            + frame("s2c", "conductor.response.error", "c2"))
            progress = CaptureProgress(path)
            before = progress.snapshot()
            self.assertEqual((before["requests"], before["replies"], before["pending"]), (2, 0, 2))

            # When the reply completes and the other socket closes, then only its request is unanswered.
            with path.open("a") as out:
                out.write("\n" + json.dumps({"kind": "ws.close", "connection": "c1", "tcp": True}) + "\n")
            after = progress.snapshot()
            self.assertEqual((after["requests"], after["replies"], after["pending"], after["unanswered"]), (2, 1, 0, 1))
            self.assertEqual(progress.snapshot(), after)


    def test_final_capture_compares_command_replies_after_the_last_input(self):
        from recording_progress import reconcile

        # Given two requests where the final reply arrives after the last sampled input.
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            trace = directory / "trace.jsonl"
            cassette = directory / "interactions.jsonl"
            commands = ["get_db_uri", "read_availability_records"]
            live = []
            steps = []
            for sequence, command in enumerate(commands, 1):
                request = str(sequence)
                live.append({"direction": "c2s", "envelope": "conductor.invoke",
                             "connection": "c1", "request": request, "method": command})
                steps.append({"dir": "c2s", "payload": {"type": "invoke", "id": sequence, "cmd": command}})
            live.extend([
                {"direction": "s2c", "envelope": "conductor.response.ok", "connection": "c1", "request": "1"},
                {"direction": "s2c", "envelope": "conductor.response.error", "connection": "c1", "request": "2"},
                {"kind": "ws.close", "connection": "c1", "tcp": True},
                {"kind": "footer"},
            ])
            trace.write_text("".join(json.dumps(row) + "\n" for row in live))
            replies = [{"dir": "s2c", "payload": {"type": "response", "id": i, "ok": ok}}
                       for i, ok in [(1, True), (2, False)]]

            def record(answers):
                cassette.write_text(json.dumps({"op": "ws", "steps": steps + answers}) + "\n")

            # Then a complete cassette matches, but swapping reply outcomes is a gap even at equal totals.
            record(replies)
            result = reconcile(trace, cassette)
            self.assertTrue(result["ok"])
            self.assertEqual(result["live"]["replies"], 2)
            record([replies[0], {"dir": "s2c", "payload": {"type": "response", "id": 2, "ok": True}}])
            result = reconcile(trace, cassette)
            self.assertFalse(result["ok"])
            self.assertEqual([row["command"] for row in result["differences"]], ["read_availability_records"])


if __name__ == "__main__":
    unittest.main()
