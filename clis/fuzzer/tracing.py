"""Send queue spans to the shared wf performance receiver over OTLP/HTTP JSON."""

from contextlib import contextmanager
import json
import logging
import os
import secrets
from time import monotonic_ns, time_ns
from urllib import request


_LOG = logging.getLogger(__name__)


def performance_endpoint():
    endpoint = os.getenv("WF_PERFORMANCE_ENDPOINT")
    if endpoint:
        return endpoint.rstrip("/") + "/v1/traces"
    return os.getenv("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT")


def _attribute(key, value):
    return {"key": key, "value": {"stringValue": value}}


class GoalTrace:
    def __init__(self, endpoint, platform):
        self.endpoint = endpoint
        self.platform = platform or "unknown"
        self.trace_id = secrets.token_hex(16) if endpoint else None
        self.active = None
        self.spans = []

    @contextmanager
    def span(self, name):
        if not self.endpoint:
            yield {}
            return
        span_id = secrets.token_hex(8)
        parent, self.active = self.active, span_id
        wall, tick = time_ns(), monotonic_ns()
        fields = {"api.outcome": "ok", "fuzzer.platform": self.platform}
        try:
            yield fields
        except Exception:
            fields["api.outcome"] = "error"
            raise
        finally:
            elapsed = monotonic_ns() - tick
            self.active = parent
            record = {"traceId": self.trace_id, "spanId": span_id, "name": f"fuzzer.{name}", "kind": 1,
                      "startTimeUnixNano": str(wall), "endTimeUnixNano": str(wall + elapsed),
                      "attributes": [_attribute(key, value) for key, value in fields.items()],
                      "status": {"code": 2 if fields["api.outcome"] == "error" else 1}}
            if parent:
                record["parentSpanId"] = parent
            self.spans.append(record)

    def call(self, name, operation):
        with self.span(name) as attributes:
            result = operation()
            if name == "tap" and isinstance(result, str):
                attributes["fuzzer.tap_method"] = result
            return result

    def flush(self):
        if not self.spans:
            return
        body = {"resourceSpans": [{
            "resource": {"attributes": [_attribute("service.name", "wf-fuzzer"),
                                        _attribute("fuzzer.platform", self.platform)]},
            "scopeSpans": [{"scope": {"name": "wf-fuzzer"}, "spans": self.spans}],
        }]}
        try:
            payload = request.Request(self.endpoint, json.dumps(body).encode(),
                                      headers={"Content-Type": "application/json"})
            with request.urlopen(payload, timeout=1) as response:
                response.read()
        except (OSError, ValueError) as error:
            _LOG.warning("Fuzzer trace export failed (%s)", type(error).__name__)
