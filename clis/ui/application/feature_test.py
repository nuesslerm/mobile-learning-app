"""Generate and verify paths for the declared cases of a fixture feature."""

from contextlib import AbstractContextManager, contextmanager
from collections.abc import Callable
from pathlib import Path
from typing import TypedDict

from ..domain.interaction import DriverError, literal_selector, visible_labels
from ..application.path_flow import checkpoint, selector
from ..application.replay import ReplayError, run
from .ports import CommandEvidence, Document, PathRepository, Validation


class FeatureScope(TypedDict):
    fixture: str
    platform: str
    feature: str



def _case(value, directory, find_cmds):
    required = {"name", "goal", "start", "approved"}
    if not find_cmds:
        required.add("end")
    if not isinstance(value, dict) or not required <= value.keys() <= required | {"end", "validate", "maxActions"}:
        raise ValueError("A feature case needs name, goal, start and approved controls; UI-only cases also need an end")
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
    return {**value, "start": checkpoint(value["start"]), "end": checkpoint(value["end"]) if "end" in value else None,
            "approved": tuple(dict.fromkeys(value["approved"])), "limit": limit,
            "validation": directory / validation if validation else None}


def load(catalog: Path, goal: str, find_cmds: tuple[str, ...], read_catalog: Callable[[Path], Document]) -> tuple[str, list[Document]]:
    data = read_catalog(catalog)
    definitions = data.get("features") if isinstance(data, dict) else None
    if not isinstance(definitions, dict) or goal not in definitions:
        raise ValueError(f"No fixture feature named {goal!r} in {catalog}")
    feature = definitions[goal]
    if not isinstance(feature, dict) or set(feature) != {"fixture", "cases"}:
        raise ValueError("A feature needs a fixture and cases")
    if not isinstance(feature["fixture"], str) or not feature["fixture"] or not isinstance(feature["cases"], list):
        raise ValueError("A feature needs a fixture name and a list of cases")
    cases = [_case(value, catalog.parent, find_cmds) for value in feature["cases"]]
    if not cases or len({value["name"] for value in cases}) != len(cases):
        raise ValueError("A feature needs uniquely named cases")
    return feature["fixture"], cases


def _check(driver, state):
    for item in state["visible"]:
        driver.assert_visible(*selector(item))


def _visible(driver, state):
    return all(driver.element(*selector(item)) is not None for item in state["visible"])


def _ready(driver, store, case, platform, choose, report, trace):
    steps = []
    visited = set()
    end = case["end"]
    _check(driver, case["start"])
    for _ in range(case["limit"]):
        snapshot = driver.observe_for_path()
        identity = store.observe(platform, snapshot)
        labels = visible_labels(snapshot)
        allowed = [label for label in case["approved"] if label in labels and (identity, label) not in visited]
        if not allowed and steps:
            break
        if not allowed:
            raise DriverError("explore", "No approved controls are visible at the starting checkpoint")
        report["generationModelCalls"] += 1
        goal = case["goal"]
        if trace:
            missing = report.get("commandEvidence", {}).get("missing", trace.targets)
            goal += " Find a path that invokes these commands: " + ", ".join(missing) + "."
        selected = choose(goal, allowed)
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
        if trace:
            report["commandEvidence"] = trace.wait(0.35)
            if not report["commandEvidence"]["met"]:
                continue
        if end is None or _visible(driver, end):
            break
    if not steps:
        raise DriverError("explore", "No approved action reached a new checkpoint")
    if trace and not report["commandEvidence"]["met"]:
        report["commandEvidence"] = trace.wait(4)
        if not report["commandEvidence"]["met"]:
            raise DriverError("explore", "Target commands not observed: " + ", ".join(report["commandEvidence"]["missing"]))
    if end is None:
        visible = visible_labels(driver.observe_for_path())
        landmark = next((label for label in case["approved"] if label in visible), None)
        if not landmark:
            raise DriverError("explore", "Target commands matched without a visible approved destination landmark")
        end = {"screen": landmark, "visible": [{"text": literal_selector(landmark)}]}
    _check(driver, end)
    steps[-1]["after"] = {**end, "observation": store.observe(platform, driver.observe_for_path())}
    return steps


@contextmanager
def _fixture(open_driver, url, validation, report, command_trace, find_cmds, validation_factory, trace_factory):
    with open_driver() as driver:
        if url:
            driver.open(url)
        run = validation_factory(validation) if validation else None
        trace = trace_factory(command_trace, find_cmds) if find_cmds else None

        def validate():
            commands = set()
            if trace:
                report["commandEvidence"] = trace.wait(4)
                if not report["commandEvidence"]["met"]:
                    raise DriverError("validate", "Target commands not observed: " + ", ".join(report["commandEvidence"]["missing"]))
                commands.update(report["commandEvidence"]["matches"])
            if run is None:
                return sorted(commands)
            result = run.wait(driver)
            report["validation"] = result
            if not result["met"]:
                raise DriverError("validate", "Completion conditions were not met")
            return sorted(commands | set(result["commands"]))

        yield driver, validate, trace


def run_cases(
    open_driver: Callable[[], AbstractContextManager[object]],
    store: PathRepository,
    *,
    catalog: Path,
    goal: str,
    platform: str,
    url: str | None,
    choose: Callable[[str, list[str]], str],
    validation_factory: Callable[[Path], Validation],
    trace_factory: Callable[[Path, tuple[str, ...]], CommandEvidence],
    read_catalog: Callable[[Path], Document],
    command_trace: Path | None = None,
    find_cmds: list[str] | tuple[str, ...] = (),
) -> Document:
    if bool(command_trace) != bool(find_cmds) or any(not command.strip() or command == "<method>" for command in find_cmds):
        raise ValueError("--find-cmds and --command-trace require each other and identifiable command names")
    fixture, cases = load(catalog, goal, tuple(find_cmds), read_catalog)
    outcomes = []
    for case in cases:
        scope: FeatureScope = {"fixture": fixture, "platform": platform, "feature": f"{goal} / {case['name']}"}
        report: Document = {"case": case["name"], "feature": scope["feature"], "generationModelCalls": 0, "deviations": []}
        start = case["start"]["screen"]
        saved = [item for item in store.candidates(start=start, **scope)
                 if set(find_cmds) <= set(item.get("commands", []))]
        try:
            with _fixture(open_driver, url, case["validation"], report, command_trace, find_cmds,
                          validation_factory, trace_factory) as (driver, validate, trace):
                if saved:
                    report.update(run(driver, store, start=start, **scope, choose=choose,
                                      approved=case["approved"], validate=validate, selected=saved[0]))
                else:
                    steps = _ready(driver, store, case, platform, choose, report, trace)
                    commands = validate()
                    report["candidate"] = store.record(steps=steps, candidate=True, commands=commands, **scope)
            if not saved:
                candidate = next(item for item in store.candidates(start=start, include_candidates=True, **scope)
                                 if item["steps"] == steps and item.get("candidate"))
                with _fixture(open_driver, url, case["validation"], report, command_trace, find_cmds,
                          validation_factory, trace_factory) as (driver, validate, _):
                    verified = run(driver, store, start=start, **scope, validate=validate, selected=candidate)
                    commands = sorted(set(report.get("validation", {}).get("commands", [])) |
                                      set(report.get("commandEvidence", {}).get("matches", {})))
                    report.update(outcome="passed-with-assistance", verification=verified,
                                  savedSegment=store.record(steps=steps, commands=commands, **scope))
        except (DriverError, OSError, ValueError) as error:
            if isinstance(error, ReplayError):
                report.update(error.report)
            report.update(outcome="condition-unmet", error=str(error))
        outcomes.append(report)
    return {"ok": all(case["outcome"] != "condition-unmet" for case in outcomes), "goal": goal, "cases": outcomes}
