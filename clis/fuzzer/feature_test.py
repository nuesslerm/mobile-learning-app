"""Generate and verify paths for the declared cases of a fixture feature."""

from contextlib import contextmanager
import json

from .driver import DriverError, literal_selector, visible_labels
from .path_flow import checkpoint, selector
from .replay import ReplayError, run
from .validators import Validation


def _case(value, directory):
    required = {"name", "goal", "start", "end", "approved"}
    if not isinstance(value, dict) or not required <= value.keys() <= required | {"validate", "maxActions"}:
        raise ValueError("A feature case needs name, goal, start, end and approved controls")
    for field in ("name", "goal"):
        if not isinstance(value[field], str) or not value[field]:
            raise ValueError(f"Case {field} must be nonempty text")
    if not isinstance(value["approved"], list) or not value["approved"] or any(
        not isinstance(label, str) or not label for label in value["approved"]
    ):
        raise ValueError("Case approved controls must be nonempty labels")
    limit = value.get("maxActions", 6)
    if type(limit) is not int or not 1 <= limit <= 30:
        raise ValueError("Case maxActions must be between 1 and 30")
    validation = value.get("validate")
    if validation is not None and (not isinstance(validation, str) or not validation):
        raise ValueError("Case validate must name a completion plan file")
    return {**value, "start": checkpoint(value["start"]), "end": checkpoint(value["end"]),
            "approved": tuple(dict.fromkeys(value["approved"])), "limit": limit,
            "validation": directory / validation if validation else None}


def load(catalog, goal):
    data = json.loads(catalog.read_text(encoding="utf-8"))
    definitions = data.get("features") if isinstance(data, dict) else None
    if not isinstance(definitions, dict) or goal not in definitions:
        raise ValueError(f"No fixture feature named {goal!r} in {catalog}")
    feature = definitions[goal]
    if not isinstance(feature, dict) or set(feature) != {"fixture", "cases"}:
        raise ValueError("A feature needs a fixture and cases")
    if not isinstance(feature["fixture"], str) or not feature["fixture"] or not isinstance(feature["cases"], list):
        raise ValueError("A feature needs a fixture name and a list of cases")
    cases = [_case(value, catalog.parent) for value in feature["cases"]]
    if not cases or len({value["name"] for value in cases}) != len(cases):
        raise ValueError("A feature needs uniquely named cases")
    return feature["fixture"], cases


def _check(driver, state):
    for item in state["visible"]:
        driver.assert_visible(*selector(item))


def _visible(driver, state):
    return all(driver.element(*selector(item)) is not None for item in state["visible"])


def _ready(driver, store, case, platform, choose, report):
    steps = []
    visited = set()
    _check(driver, case["start"])
    for _ in range(case["limit"]):
        snapshot = driver.observe_for_path()
        identity = store.observe(platform, snapshot)
        labels = visible_labels(snapshot)
        allowed = [label for label in case["approved"] if label in labels and (identity, label) not in visited]
        if not allowed and steps:
            _check(driver, case["end"])
            break
        if not allowed:
            raise DriverError("explore", "No approved controls are visible at the starting checkpoint")
        report["generationModelCalls"] += 1
        selected = choose(case["goal"], allowed)
        if selected not in allowed:
            raise DriverError("planner", "Exploration selected a control outside the approved choices")
        visited.add((identity, selected))
        action = {"verb": "tap-on", "strategy": "text", "selector": literal_selector(selected)}
        try:
            driver.tap(action["strategy"], action["selector"])
        except DriverError as error:
            report["deviations"].append({"at": selected, "error": str(error), "observation": identity})
            continue
        if steps:
            stage = {"screen": selected, "visible": [{"text": action["selector"]}], "observation": identity}
            steps[-1]["after"] = stage
        else:
            stage = {**case["start"], "observation": identity}
        steps.append({"before": stage, "action": action})
        if _visible(driver, case["end"]):
            break
    if not steps:
        raise DriverError("explore", "No approved action reached a new checkpoint")
    _check(driver, case["end"])
    steps[-1]["after"] = {**case["end"], "observation": store.observe(platform, driver.observe_for_path())}
    return steps


@contextmanager
def _fixture(open_driver, url, validation, report):
    with open_driver() as driver:
        if url:
            driver.open(url)
        run = Validation(validation) if validation else None

        def validate():
            if run is None:
                return ()
            result = run.wait(driver)
            report["validation"] = result
            if not result["met"]:
                raise DriverError("validate", "Completion conditions were not met")
            return result["commands"]

        yield driver, validate


def run_cases(open_driver, store, *, catalog, goal, platform, url, choose):
    fixture, cases = load(catalog, goal)
    outcomes = []
    for case in cases:
        scope = {"fixture": fixture, "platform": platform, "feature": f"{goal} / {case['name']}"}
        report = {"case": case["name"], "feature": scope["feature"], "generationModelCalls": 0, "deviations": []}
        start = case["start"]["screen"]
        saved = store.candidates(start=start, **scope)
        try:
            with _fixture(open_driver, url, case["validation"], report) as (driver, validate):
                if saved:
                    report.update(run(driver, store, start=start, **scope, choose=choose,
                                      approved=case["approved"], validate=validate))
                else:
                    steps = _ready(driver, store, case, platform, choose, report)
                    commands = validate()
                    report["candidate"] = store.record(steps=steps, candidate=True, commands=commands, **scope)
            if not saved:
                candidate = next(item for item in store.candidates(start=start, include_candidates=True, **scope)
                                 if item["steps"] == steps and item.get("candidate"))
                with _fixture(open_driver, url, case["validation"], report) as (driver, validate):
                    verified = run(driver, store, start=start, **scope, validate=validate, selected=candidate)
                    commands = report.get("validation", {}).get("commands", [])
                    report.update(outcome="passed-with-assistance", verification=verified,
                                  savedSegment=store.record(steps=steps, commands=commands, **scope))
        except (DriverError, OSError, ValueError) as error:
            if isinstance(error, ReplayError):
                report.update(error.report)
            report.update(outcome="condition-unmet", error=str(error))
        outcomes.append(report)
    return {"ok": all(case["outcome"] != "condition-unmet" for case in outcomes), "goal": goal, "cases": outcomes}
