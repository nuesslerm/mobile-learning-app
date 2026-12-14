import io
import json
import unittest
from unittest.mock import patch

from fuzzer.infrastructure.tracing import GoalTrace, with_run_id


class TraceTest(unittest.TestCase):
    def test_given_better_stack_when_flushing_then_traces_and_gauges_share_the_run_id(self):
        env = {"WF_FUZZER_TELEMETRY": "betterstack", "BETTERSTACK_OTLP_HOST": "fixture.betterstackdata.com",
               "BETTERSTACK_OTLP_TOKEN": "fixture-token"}
        with patch.dict("os.environ", env):
            tracer = GoalTrace(None, "browser")
        with tracer.span("crawl"):
            tracer.call("tap", lambda: None)
        with patch("fuzzer.infrastructure.tracing.request.urlopen", side_effect=lambda *a, **k: io.BytesIO(b"{}")) as post:
            receipt = tracer.flush({"fuzzer.crawl.attempted": (1, "1")})
        trace_call, metric_call = [call.args[0] for call in post.call_args_list]
        self.assertEqual([call.full_url for call in (trace_call, metric_call)],
                         ["https://fixture.betterstackdata.com/v1/traces", "https://fixture.betterstackdata.com/v1/metrics"])
        self.assertEqual(trace_call.get_header("Authorization"), "Bearer fixture-token")
        spans = json.loads(trace_call.data)["resourceSpans"][0]
        metrics = json.loads(metric_call.data)["resourceMetrics"][0]
        self.assertEqual(spans["resource"], metrics["resource"])
        point = metrics["scopeMetrics"][0]["metrics"][0]["gauge"]["dataPoints"][0]
        self.assertEqual(point["attributes"], [{"key": "fuzzer.run_id", "value": {"stringValue": receipt["runId"]}}])
        self.assertEqual(point["asDouble"], 1)
        self.assertTrue(receipt["tracesAccepted"] and receipt["metricsAccepted"])
        self.assertEqual(with_run_id("/fixture?desktop=empty#welcome", receipt["runId"]),
                         f"/fixture?desktop=empty&wfRun={receipt['runId']}#welcome")

    def test_given_a_queue_goal_when_exporting_then_the_shared_receiver_gets_nested_spans(self):
        tracer = GoalTrace("http://127.0.0.1:4318/v1/traces", "ios")
        with tracer.span("goal") as goal:
            tracer.call("accessibility", lambda: [])
            tracer.call("tap", lambda: "native-button")
            goal["api.outcome"] = "passed"
        with patch("fuzzer.infrastructure.tracing.request.urlopen", return_value=io.BytesIO(b"{}")) as post:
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
