"""Record and reuse a segment from a named fixture checkpoint."""

from .driver import DriverError


def selector(value):
    if not isinstance(value, dict) or len(value) != 1:
        raise ValueError("A selector needs one id or text pattern")
    strategy, pattern = next(iter(value.items()))
    if strategy not in ("id", "text") or not isinstance(pattern, str) or not pattern:
        raise ValueError("A selector needs one id or text pattern")
    return strategy, pattern


def checkpoint(value):
    if not isinstance(value, dict) or set(value) != {"screen", "visible"}:
        raise ValueError("A checkpoint needs a screen and visible selectors")
    if not isinstance(value["screen"], str) or not value["screen"]:
        raise ValueError("A checkpoint needs a screen name")
    if not isinstance(value["visible"], list) or not value["visible"]:
        raise ValueError("A checkpoint needs at least one visible selector")
    for item in value["visible"]:
        selector(item)
    return value


def plan_steps(plan):
    if not isinstance(plan, dict) or set(plan) != {"start", "steps"}:
        raise ValueError("A recording plan needs a starting checkpoint and steps")
    if not isinstance(plan["steps"], list) or not plan["steps"]:
        raise ValueError("A recording plan needs at least one action")
    state = checkpoint(plan["start"])
    for step in plan["steps"]:
        if not isinstance(step, dict) or set(step) != {"tap", "arrive"}:
            raise ValueError("A step needs a tap selector and destination checkpoint")
        strategy, pattern = selector(step["tap"])
        arrival = checkpoint(step["arrive"])
        yield state, {"verb": "tap-on", "strategy": strategy, "selector": pattern}, arrival
        state = arrival


def _check(driver, screen):
    for item in screen["visible"]:
        driver.assert_visible(*selector(item))


def _capture(driver, store, platform, screen):
    _check(driver, screen)
    return {**screen, "observation": store.observe(platform, driver.observe_for_path())}


def record(driver, store, *, fixture, platform, feature, plan):
    recipe = list(plan_steps(plan))
    current = _capture(driver, store, platform, recipe[0][0])
    steps = []
    for _, action, end in recipe:
        driver.tap(action["strategy"], action["selector"])
        after = _capture(driver, store, platform, end)
        steps.append({"before": current, "action": action, "after": after})
        current = after
    digest = store.record(fixture=fixture, platform=platform, feature=feature, steps=steps)
    return {"segment": digest, "steps": steps}


def replay(driver, store, *, fixture, platform, start, feature):
    candidates = store.candidates(fixture=fixture, platform=platform, start=start, feature=feature)
    if not candidates:
        raise DriverError("replay", f"No saved segment for {start!r} and {feature!r}")
    segment = candidates[0]
    steps = segment["steps"]
    _check(driver, steps[0]["before"])
    for step in steps:
        action = step["action"]
        if action["verb"] != "tap-on":
            raise DriverError("replay", "Saved action is unsupported")
        driver.tap(action["strategy"], action["selector"])
        _check(driver, step["after"])
    return {"start": start, "end": segment["end"], "replayedSteps": len(steps)}
