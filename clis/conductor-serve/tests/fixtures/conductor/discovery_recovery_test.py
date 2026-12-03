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
        # Given a saved Settings route whose first exploration control will reject the tap.
        home = '- button "Settings" [ref=e1]'
        settings = '\n'.join(('- button "Sync" [ref=e2]', '- button "Back" [ref=e3]', '- button "Appearance" [ref=e4]'))
        destination = '- heading "Appearance" [ref=e5]'
        start = agent_journey.checkpoint_screen(home)[0]
        end = agent_journey.checkpoint_screen(settings)[0]
        attempt = {
            "attempt": "recovery",
            "driver": "agent",
            "flow": "workspace-navigation",
            "goal": "Explore Settings",
            "baseline": "workspace-chat.lua",
            "discovery": {"coverage": "prior.json", "seconds": 10, "previousFlows": [],
                          "checkpointRoute": [{"screen": start, "target": "button Settings", "nextScreen": end}]},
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
                screen = {"e1": settings, "e4": destination}[ref]
                inputs.append({"kind": "tap", "ref": ref})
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
            self.assertEqual(context["choices"], {"e3": "button Back", "e4": "button Appearance"})
            return {"tap": "e4"}

        # When the browser rejects Sync, then the live choices allow a different branch.
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            task_path = root / "task.json"
            task_path.write_text(json.dumps(attempt))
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
            self.assertEqual(report["failedInputs"], [{"screen": end, "target": "button Sync"}])
            self.assertEqual(report["actions"][0]["target"], "button Appearance")
            self.assertEqual(report["stop"], "reset")
            self.assertEqual(attempted, ["e1", "e2", "e4"])


if __name__ == "__main__":
    unittest.main()
