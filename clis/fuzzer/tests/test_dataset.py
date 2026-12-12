import json
import unittest

from fuzzer.dataset import path_metrics


class DatasetTest(unittest.TestCase):
    def test_given_a_journey_with_a_detour_and_a_replay_failure_when_compared_then_both_are_reported(self):
        plan = {"met": True, "checks": {"kind": "visible", "selector": {"id": "complete"}}}
        steps = [{"source": "root", "action": "open", "destination": "side"},
                 {"source": "side", "action": "confirm", "destination": "done"}]
        path = {"name": "review", "destination": "done", "steps": steps, "completion": json.dumps(plan)}
        route = [{"screen": step["source"], "target": step["action"], "nextScreen": step["destination"]}
                 for step in steps]
        baseline = {"name": "review", "route": route, "pathDurationMs": 900, **plan}
        failure = {"name": "review", "route": route, "pathDurationMs": 800, "met": False, "error": "checkpoint changed"}
        graph = {
            "start": "root",
            "screens": {"root": {"open": {"side": {"durationMs": 350}}, "shortcut": {"done": {}}},
                        "side": {"confirm": {"done": {"durationMs": 150}}}},
            "blocked": {"side": {"confirm": "checkpoint changed"}},
            "journeyReplays": {"journey": [baseline, failure]},
        }

        comparison = path_metrics(graph, path)

        self.assertEqual(comparison["actionCount"], 2)
        self.assertEqual(comparison["shortestActions"], 1)
        self.assertEqual(comparison["detourActions"], 1)
        self.assertEqual(comparison["timeToCompletionMs"], 900)
        self.assertEqual(comparison["recordedActionMs"], 500)
        self.assertEqual(comparison["blockedSteps"], [{"step": 1, "reason": "checkpoint changed"}])
        self.assertEqual(comparison["replayDeviations"], [failure])
