"""Verify source-derived navigation checks through a fixture driver."""

from time import monotonic

from ..domain.interaction import DriverError, literal_selector


def fixture_route(observation):
    observed = observation.get("route")
    if not observed:
        raise DriverError("navigation-contract", "The browser fixture must expose fuzzer-fixture-route")
    if observed == "/mla-tamagui" or observed.startswith("/mla-tamagui/"):
        observed = observed.removeprefix("/mla-tamagui")
    return observed.rstrip("/") or "/"


def header_control(observation, kind):
    for row in observation["accessibility"]:
        if row.get("role") != "button":
            continue
        name = (row.get("name") or "").casefold()
        identity = row.get("id") or ""
        is_menu = name in {"open menu", "open app menu", "open drawer"} or identity.endswith("HeaderMenu")
        is_back = name in {"back", "go back", "back to library"} or identity.endswith(("HeaderBack", "NavigationBack"))
        if (kind == "menu" and is_menu) or (kind == "back" and is_back):
            return {"strategy": "id", "value": identity} if identity else {"strategy": "text", "value": row["name"]}
    return None


def child_header(driver, target):
    deadline = monotonic() + 3
    while True:
        observation = driver.observe_for_path()
        back = header_control(observation, "back")
        if back and observation.get("route") and fixture_route(observation) == target:
            return target, back
        if monotonic() >= deadline:
            return fixture_route(observation), back


def tap(driver, selector):
    driver.tap(selector["strategy"], literal_selector(selector["value"]))


def verify_sidebar_child(driver, case, reset, screenshots=None):
    if case["kind"] != "sidebar-child-return" or not case["runnable"]:
        raise ValueError("Select an executable sidebar-child-return contract")
    started = monotonic()
    driver.open(reset)
    result = {
        "contract": case["id"], "route": case["route"], "child": case["target"],
        "entrySelector": case["entry"]["selector"]["value"],
        "childSelector": case["interaction"]["selector"]["value"],
        "candidateIds": [case["entry"]["candidate"], case["interaction"]["candidate"]],
    }

    def finish(outcome):
        return {**result, "outcome": outcome, "passed": outcome == "pass",
                "durationMs": round((monotonic() - started) * 1000)}

    def capture(name):
        if screenshots:
            image = screenshots / f"{name}.png"
            driver.screenshot(image)
            result.setdefault("screenshots", {})[name] = str(image)

    menu = header_control(driver.observe_for_path(), "menu")
    if not menu:
        return finish("fixture-menu-missing")
    tap(driver, menu)
    entry = case["entry"]["selector"]
    driver.assert_visible(entry["strategy"], literal_selector(entry["value"]))
    tap(driver, entry)
    result["opened"] = fixture_route(driver.observe_for_path())
    capture("sidebar-destination")
    if result["opened"] != case["route"]:
        return finish("wrong-sidebar-destination")
    tap(driver, case["interaction"]["selector"])
    result["openedChild"], back = child_header(driver, case["target"])
    capture("child")
    if result["openedChild"] != case["target"]:
        return finish("wrong-child-destination")
    if not back:
        return finish("child-back-missing")
    tap(driver, back)
    result["returnedTo"] = fixture_route(driver.observe_for_path())
    capture("after-back")
    if result["returnedTo"] != case["route"]:
        return finish("child-back-left-area")
    menu = header_control(driver.observe_for_path(), "menu")
    if menu:
        tap(driver, menu)
        driver.assert_visible(entry["strategy"], literal_selector(entry["value"]))
        capture("drawer-reopened")
        return finish("pass")
    back = header_control(driver.observe_for_path(), "back")
    if back:
        tap(driver, back)
        result["rootBackLandedOn"] = fixture_route(driver.observe_for_path())
        capture("unexpected-landing")
        return finish("root-menu-replaced-by-back")
    return finish("root-menu-missing")
