"""Run a saved segment and recover a rejected step within a disposable fixture."""

from copy import deepcopy
import time

from .driver import DriverError, literal_selector, visible_labels
from .path_flow import selector


def _check(driver, screen):
    def sample():
        values = [driver.assert_visible(*selector(item)) for item in screen["visible"]]
        return [value.get("value") if isinstance(value, dict) else value for value in values]

    previous = sample()
    deadline = time.monotonic() + 3
    while True:
        current = sample()
        if current == previous:
            return
        if time.monotonic() >= deadline:
            raise DriverError("checkpoint", f"Landmarks did not settle on {screen['screen']!r}")
        previous = current


class ReplayError(DriverError):
    def __init__(self, error, report):
        super().__init__("replay", str(error), error.evidence)
        self.report = {**report, "outcome": "condition-unmet"}


def _tap(driver, action):
    if action["verb"] != "tap-on":
        raise DriverError("replay", "Saved action is unsupported")
    driver.tap(action["strategy"], action["selector"])


def _observe(driver, store, platform, report):
    report["hierarchyReads"] += 1
    return store.observe(platform, driver.observe_for_path())


def _recover(driver, store, scope, report, *, name, action, choose, approved, error):
    platform = scope["platform"]
    live = driver.observe_for_path()
    report["hierarchyReads"] += 1
    observation = store.observe(platform, live)
    if platform == "browser" and "dom" in live:
        visible = visible_labels({"elements": live["dom"]})
        visible.update(row.get("name") for row in live["accessibility"])
    else:
        visible = visible_labels(live)
    candidates = [label for label in approved if label in visible]
    deviation = {"at": name, "error": str(error), "observation": observation,
                 "visibleApprovedControls": candidates}
    if action is not None:
        deviation["failedAction"] = action
    report["deviations"].append(deviation)
    if choose is None or not candidates:
        raise ReplayError(error, report)
    try:
        if report["modelCalls"] >= 3:
            raise DriverError("planner", "Recovery reached the three-decision limit")
        report["modelCalls"] += 1
        context = f"The saved action {action['selector']!r} was rejected. " if action else ""
        selected = choose(context + f"Reach {name!r} while testing {scope['feature']!r}.", candidates)
        if selected not in candidates:
            raise DriverError("planner", "Recovery selected a control outside the approved choices")
        chosen = {"verb": "tap-on", "strategy": "text", "selector": literal_selector(selected)}
        _tap(driver, chosen)
    except DriverError as recovery:
        raise ReplayError(recovery, report) from recovery
    deviation["recoveryAction"] = chosen
    return chosen, selected, observation


def run(driver, store, *, fixture, platform, start, feature=None, command=None, choose=None, approved=(), validate=None):
    if command is None:
        candidates = store.candidates(fixture=fixture, platform=platform, start=start, feature=feature)
    else:
        candidates = store.by_command(fixture=fixture, platform=platform, start=start, command=command)
    if not candidates:
        raise DriverError("replay", f"No saved segment for {start!r} and {(command or feature)!r}")
    segment = candidates[0]
    scope = {"fixture": fixture, "platform": platform, "feature": segment["feature"]}
    steps = deepcopy(segment["steps"])
    report = {"start": start, "end": segment["end"], "replayedSteps": 0,
              "hierarchyReads": 0, "modelCalls": 0, "deviations": []}
    try:
        _check(driver, steps[0]["before"])
    except DriverError as error:
        report["deviations"].append({"at": start, "error": str(error)})
        raise ReplayError(error, report) from error

    for index, step in enumerate(steps):
        try:
            _tap(driver, step["action"])
        except DriverError as error:
            destination = step["after"]
            action, _, observed = _recover(
                driver, store, scope, report, name=destination["screen"], action=step["action"],
                choose=choose, approved=approved, error=error,
            )
            try:
                _check(driver, destination)
            except DriverError as failed:
                raise ReplayError(failed, report) from failed
            step["action"] = action
            step["before"]["observation"] = observed
            if index:
                steps[index - 1]["after"] = step["before"]
            step["after"]["observation"] = _observe(driver, store, platform, report)
            if index + 1 < len(steps):
                steps[index + 1]["before"] = step["after"]
        report["replayedSteps"] += 1

    destination = steps[-1]["after"]
    try:
        _check(driver, destination)
    except DriverError as error:
        action, selected, observation = _recover(
            driver, store, scope, report, name=destination["screen"], action=None,
            choose=choose, approved=approved, error=error,
        )
        try:
            _check(driver, destination)
        except DriverError as failed:
            raise ReplayError(failed, report) from failed
        recovery = {"screen": "recovery", "visible": [{"text": literal_selector(selected)}],
                    "observation": observation}
        steps[-1]["after"] = recovery
        steps.append({"before": recovery, "action": action,
                      "after": {**destination, "observation": _observe(driver, store, platform, report)}})

    commands = validate() if validate else ()
    if report["deviations"]:
        candidate = store.record(steps=steps, candidate=True, commands=commands, **scope)
        report.update(outcome="passed-with-assistance", candidate=candidate)
    else:
        report["outcome"] = "replayed"
    return report
