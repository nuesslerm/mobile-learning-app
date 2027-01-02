"""Evaluate composable UI and fixture evidence captured within one run window."""

from dataclasses import dataclass
from typing import Any
import json
import os
from pathlib import Path
import time

from ..domain.checkpoints import stable_key
from ..domain.interaction import selector


@dataclass(frozen=True)
class Cursor:
    file: Path
    identity: tuple[int, int] | None
    size: int

    @classmethod
    def mark(cls, file: Path) -> "Cursor":
        try:
            state = file.stat()
        except FileNotFoundError:
            return cls(file, None, 0)
        return cls(file, (state.st_dev, state.st_ino), state.st_size)

    def events(self) -> list[dict[str, Any]]:
        try:
            stream = self.file.open("rb")
        except FileNotFoundError:
            if self.identity is not None:
                raise ValueError(f"Evidence stream {self.file.name!r} disappeared")
            return []
        with stream:
            state = os.fstat(stream.fileno())
            if self.identity is not None and (
                (state.st_dev, state.st_ino) != self.identity or state.st_size < self.size
            ):
                raise ValueError(f"Evidence stream {self.file.name!r} was replaced or truncated")
            stream.seek(self.size)
            try:
                return [json.loads(line) for line in stream.readlines() if line.endswith(b"\n") and line.strip()]
            except (ValueError, UnicodeError) as error:
                raise ValueError(f"Malformed evidence in {self.file.name!r}") from error


_FIELDS = {
    "http": ({"source", "method", "route"}, {"status", "queryKey"}),
    "mock": ({"source", "name"}, set()),
    "rpc": ({"source", "method"}, {"outcome"}),
    "state": ({"source", "projection"}, {"before", "after"}),
}


def _tree(node, source_names, run_id):
    if not isinstance(node, dict) or len(node) != 1:
        raise ValueError("A validator needs one kind")
    kind, data = next(iter(node.items()))
    if kind in ("all", "any"):
        if not isinstance(data, list) or not data:
            raise ValueError(f"Validator {kind} needs at least one child")
        return kind, [_tree(child, source_names, run_id) for child in data]
    if kind == "visible":
        return kind, selector(data)
    if kind not in _FIELDS or not isinstance(data, dict):
        raise ValueError(f"Unknown validator kind {kind!r}")
    required, optional = _FIELDS[kind]
    if not required <= data.keys() <= required | optional:
        raise ValueError(f"Unexpected fields in {kind} validator")
    if any(not isinstance(value, str) or not value for key, value in data.items()
           if key not in ("status", "before", "after")):
        raise ValueError(f"{kind} validator expects nonempty text fields")
    if kind == "state" and (
        not {"before", "after"} & data.keys()
        or any(not isinstance(data[key], dict) or not data[key] for key in ("before", "after") if key in data)
    ):
        raise ValueError("State validation needs expected before or after fields")
    if "status" in data and (type(data["status"]) is not int or not 100 <= data["status"] <= 599):
        raise ValueError("HTTP status must be an integer from 100 to 599")
    if data["source"] not in source_names:
        raise ValueError(f"Unknown evidence source {data['source']!r}")
    if kind in ("mock", "state") and not run_id:
        raise ValueError(f"{kind} validation requires a fixture runId")
    return kind, data


def _http(events, want):
    responses = {event.get("exchange"): event for event in events if event.get("kind") == "http.response"}
    for row in events:
        if row.get("kind") != "http.request" or row.get("method") != want["method"] or row.get("route") != want["route"]:
            continue
        if "queryKey" in want and want["queryKey"] not in row.get("query", []):
            continue
        response = responses.get(row.get("exchange"), {})
        if "status" in want and response.get("status") != want["status"]:
            continue
        return {"source": want["source"], "exchange": row["exchange"], "requestSeq": row["seq"],
                "responseSeq": response.get("seq")}
    return None


def _fixture_event(events, want, run_id):
    return next((
        {"source": want["source"], "name": want["name"], "runId": run_id}
        for event in events
        if event.get("kind") == "mock" and event.get("name") == want["name"] and event.get("runId") == run_id
    ), None)



def _state(events, want, run_id):
    phases = [field for field in ("before", "after") if field in want]
    for row in reversed(events):
        if row.get("kind") != "state" or row.get("projection") != want["projection"] or row.get("runId") != run_id:
            continue
        observed = {}
        for phase in phases:
            value = row.get(phase)
            observed[phase] = {key: value[key] for key in want[phase] if key in value} if isinstance(value, dict) else {}
        evidence = {"source": want["source"], "projection": want["projection"], "runId": run_id, **observed}
        return all(stable_key(observed[phase]) == stable_key(want[phase]) for phase in phases), evidence
    return False, None


def _spans(events):
    for event in events:
        for resource in event.get("resourceSpans", []):
            for scope in resource.get("scopeSpans", []):
                yield from scope.get("spans", [])


def _rpc(events, want, since):
    for span in _spans(events):
        if span.get("name") != "orca.rpc." + want["method"] or int(span.get("startTimeUnixNano", 0)) < since:
            continue
        fields = {field.get("key"): field.get("value", {}).get("stringValue") for field in span.get("attributes", [])}
        if "outcome" in want and fields.get("api.outcome") != want["outcome"]:
            continue
        return {"source": want["source"], "method": want["method"], "spanId": span.get("spanId"),
                "outcome": fields.get("api.outcome")}
    return None


def _commands(result):
    if result["met"]:
        if result["kind"] == "rpc":
            yield result["evidence"]["method"]
        for child in result.get("children", []):
            yield from _commands(child)


class Validation:
    def __init__(self, path):
        data = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict) or not {"conditions"} <= data.keys() <= {"conditions", "sources", "runId", "timeoutSeconds"}:
            raise ValueError("A validation plan needs conditions and optional sources, runId and timeoutSeconds")
        self.run_id = data.get("runId")
        if self.run_id is not None and (not isinstance(self.run_id, str) or not self.run_id):
            raise ValueError("Validation runId must be nonempty text")
        self.timeout = data.get("timeoutSeconds", 4)
        if type(self.timeout) not in (int, float) or not 0 <= self.timeout <= 30:
            raise ValueError("Validation timeoutSeconds must be between 0 and 30")
        sources = data.get("sources", {})
        if not isinstance(sources, dict) or any(not isinstance(value, str) or not value for value in sources.values()):
            raise ValueError("Validation sources must name JSONL files")
        self.tree = _tree(data["conditions"], sources.keys(), self.run_id)
        self.sources = {name: Cursor.mark(path.parent / file) for name, file in sources.items()}
        self.started_ns = time.time_ns()

    def _evaluate(self, node, driver, snapshots):
        kind, data = node
        if kind in ("all", "any"):
            children = [self._evaluate(child, driver, snapshots) for child in data]
            combine = all if kind == "all" else any
            return {"kind": kind, "met": combine(child["met"] for child in children), "children": children}
        if kind == "visible":
            value = driver.element(*data)
            return {"kind": kind, "met": value is not None, "selector": dict([data])}
        events = snapshots[data["source"]]
        if kind == "http":
            evidence = _http(events, data)
        elif kind == "mock":
            evidence = _fixture_event(events, data, self.run_id)
        elif kind == "state":
            met, evidence = _state(events, data, self.run_id)
            return {"kind": kind, "met": met, "expected": data, "evidence": evidence}
        else:
            evidence = _rpc(events, data, self.started_ns)
        return {"kind": kind, "met": evidence is not None, "expected": data, "evidence": evidence}

    def check(self, driver):
        snapshots = {name: cursor.events() for name, cursor in self.sources.items()}
        if any(not isinstance(event, dict) for events in snapshots.values() for event in events):
            raise ValueError("Evidence streams must contain JSON objects")
        result = self._evaluate(self.tree, driver, snapshots)
        return {"met": result["met"], "checks": result, "commands": sorted(set(_commands(result)))}

    def wait(self, driver):
        deadline = time.monotonic() + self.timeout
        while True:
            result = self.check(driver)
            if result["met"] or time.monotonic() >= deadline:
                return result
            time.sleep(0.1)
