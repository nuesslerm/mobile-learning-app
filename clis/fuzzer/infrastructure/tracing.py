"""Send queue spans to the shared wf performance receiver over OTLP/HTTP JSON."""

from collections.abc import Callable, Iterator
from contextlib import contextmanager
import json
import logging
import os
import re
import secrets
from time import monotonic_ns, time_ns
from urllib import request
from urllib.parse import parse_qsl, urlencode, urlsplit, urlunsplit

from ..application.ports import Document, T

_LOG = logging.getLogger(__name__)


def performance_endpoint():
    endpoint = os.getenv("WF_PERFORMANCE_ENDPOINT")
    if endpoint:
        return endpoint.rstrip("/") + "/v1/traces"
    return os.getenv("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT")


def _attribute(key, value):
    return {"key": key, "value": {"stringValue": value}}


def with_run_id(url, run_id):
    parts = urlsplit(url)
    if not run_id or (parts.scheme and parts.scheme not in ("http", "https")):
        return url
    fields = [(key, value) for key, value in parse_qsl(parts.query, keep_blank_values=True) if key != "wfRun"]
    return urlunsplit(parts._replace(query=urlencode([*fields, ("wfRun", run_id)])))


def ingest_origin(host):
    return f"https://{host}" if re.fullmatch(r"[a-z0-9][a-z0-9.-]*\.betterstackdata\.com", host) else None


def _better_stack():
    if os.getenv("WF_FUZZER_TELEMETRY") != "betterstack":
        return None
    host = ingest_origin(os.getenv("BETTERSTACK_OTLP_HOST", ""))
    token = os.getenv("BETTERSTACK_OTLP_TOKEN", "")
    return (host, token) if host and token else None


def _post(url, body, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    try:
        payload = request.Request(url, json.dumps(body).encode(), headers=headers)
        with request.urlopen(payload, timeout=6 if token else 1) as response:
            answer = json.loads(response.read() or b"{}")
        partial = answer.get("partialSuccess", {}) if isinstance(answer, dict) else None
        return isinstance(partial, dict) and not any(partial.values())
    except (OSError, ValueError):
        return False


class GoalTrace:
    def __init__(self, endpoint, platform, *, fixture=None):
        self.endpoint = endpoint
        self.better_stack = _better_stack()
        self.requested = os.getenv("WF_FUZZER_TELEMETRY") == "betterstack"
        self.platform = platform or "unknown"
        self.fixture = fixture
        self.trace_id = secrets.token_hex(16) if endpoint or self.better_stack else None
        self.run_id: str | None = f"fuzz-{self.trace_id}" if self.better_stack else None
        self.active = None
        self.spans = []

    def resource(self):
        fields = [_attribute("service.name", "wf-fuzzer"), _attribute("fuzzer.platform", self.platform)]
        if self.run_id:
            fields.append(_attribute("fuzzer.run_id", self.run_id))
        if self.fixture:
            fields.append(_attribute("fuzzer.fixture", self.fixture))
        return {"attributes": fields}

    @contextmanager
    def span(self, name: str) -> Iterator[Document]:
        if not self.trace_id:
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

    def call(self, name: str, operation: Callable[[], T]) -> T:
        with self.span(name) as attributes:
            result = operation()
            if name == "tap" and isinstance(result, str):
                attributes["fuzzer.tap_method"] = result
            return result

    def flush(self, measurements=None):
        if not self.spans:
            return {"status": "unconfigured"} if self.requested else None
        body = {"resourceSpans": [{
            "resource": self.resource(),
            "scopeSpans": [{"scope": {"name": "wf-fuzzer"}, "spans": self.spans}],
        }]}
        if self.endpoint and not _post(self.endpoint, body):
            _LOG.warning("Fuzzer trace export to the performance receiver failed")
        if not self.better_stack:
            return {"status": "unconfigured"} if self.requested else None
        host, token = self.better_stack
        traces = _post(host + "/v1/traces", body, token)
        metrics = None
        if measurements:
            point = {"timeUnixNano": str(time_ns()), "attributes": [_attribute("fuzzer.run_id", self.run_id)]}
            gauges = [
                {"name": name, "unit": unit, "gauge": {"dataPoints": [{**point, "asDouble": value}]}}
                for name, (value, unit) in measurements.items()
            ]
            metrics = _post(host + "/v1/metrics", {"resourceMetrics": [{
                "resource": self.resource(),
                "scopeMetrics": [{"scope": {"name": "wf-fuzzer"}, "metrics": gauges}],
            }]}, token)
        return {"runId": self.run_id, "traceId": self.trace_id, "tracesAccepted": traces, "metricsAccepted": metrics}
