import io
import json
import unittest
from unittest.mock import patch

from fuzzer.tracing import GoalTrace


class TraceTest(unittest.TestCase):
    def test_given_a_queue_goal_when_exporting_then_the_shared_receiver_gets_nested_spans(self):
        tracer = GoalTrace("http://127.0.0.1:4318/v1/traces", "ios")
        with tracer.span("goal") as goal:
            tracer.call("accessibility", lambda: [])
            tracer.call("tap", lambda: "native-button")
            goal["api.outcome"] = "passed"
        with patch("fuzzer.tracing.request.urlopen", return_value=io.BytesIO(b"{}")) as post:
            tracer.flush()
        payload = json.loads(post.call_args.args[0].data)
        resource = payload["resourceSpans"][0]
        self.assertIn({"key": "service.name", "value": {"stringValue": "wf-fuzzer"}},
                      resource["resource"]["attributes"])
        spans = {span["name"]: span for span in resource["scopeSpans"][0]["spans"]}
        for name in ("fuzzer.accessibility", "fuzzer.tap"):
            self.assertEqual(spans[name]["traceId"], spans["fuzzer.goal"]["traceId"])
            self.assertEqual(spans[name]["parentSpanId"], spans["fuzzer.goal"]["spanId"])
        self.assertIn({"key": "fuzzer.tap_method", "value": {"stringValue": "native-button"}},
                      spans["fuzzer.tap"]["attributes"])
