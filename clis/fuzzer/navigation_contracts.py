"""Generate navigation checks from the static interaction map."""

from collections import defaultdict
from time import monotonic
from urllib.parse import urlsplit

from .checkpoints import stable_key
from .driver import DriverError, literal_selector


SCHEMA = "fuzzer-navigation-contracts/1"
NAVIGATION = {"link", "push", "navigate", "replace"}
SHEET_OPENS = {"sheet-open", "open"}


def selector_for(candidate):
    selector = candidate.get("selector") or {}
    return selector if selector.get("strategy") in ("id", "text") and selector.get("value") else None


def target_route(action):
    target = action.get("target")
    if not isinstance(target, str) or not target.startswith("/") or target.startswith("//"):
        return None
    return urlsplit(target).path.rstrip("/") or "/"


def contract(kind, *, route, entry=None, interaction=None, target=None, runnable, **extra):
    result = {
        "kind": kind, "route": route, "entry": entry, "interaction": interaction,
        "target": target, "runnable": runnable, **extra,
    }
    result["id"] = stable_key([
        kind, route, entry and entry["candidate"], interaction and interaction["candidate"], target,
    ])
    return result


def reference(action):
    return {"candidate": action["id"], "selector": selector_for(action), "source": action["source"]}


def plan(mapping):
    if mapping.get("schema") != "fuzzer-interaction-map/1":
        raise ValueError("Expected a fuzzer-interaction-map/1 document")
    routes = {route["route"]: route for route in mapping["routes"]}
    candidates = mapping["interactions"]
    by_route = defaultdict(list)
    for candidate in candidates:
        by_route[candidate["route"]].append(candidate)

    checks = []
    risks = []
    for action in by_route[None]:
        entry_route = target_route(action)
        if entry_route not in routes:
            continue
        entry = reference(action)
        if action["entryMode"] == "open-drawer" and action["action"] == "push":
            checks.append(contract(
                "drawer-push-return", route=entry_route, entry=entry, runnable=bool(entry["selector"]),
                expect="Back closes the pushed screen and reveals the previously open sidebar",
            ))
            continue
        if action["entryMode"] != "sidebar":
            continue
        checks.append(contract(
            "sidebar-entry", route=entry_route, entry=entry, runnable=bool(entry["selector"]),
            expect="the destination opens and its menu reopens the sidebar",
        ))
        for child in by_route[entry_route]:
            if child["event"] == "onBack" and child["action"] == "back":
                risks.append({
                    "kind": "sidebar-root-can-expose-back",
                    "route": entry_route,
                    "entry": entry,
                    "interaction": reference(child),
                    "possibleTarget": target_route(child),
                    "certainty": "runtime-dependent",
                })
            destination = target_route(child)
            if child["action"] not in NAVIGATION or not destination or destination == entry_route:
                continue
            interaction = reference(child)
            can_go_back = child["action"] != "replace" and destination in routes and not routes[destination]["dynamic"]
            checks.append(contract(
                "sidebar-child-return", route=entry_route, entry=entry, interaction=interaction,
                target=destination, runnable=bool(entry["selector"] and interaction["selector"] and can_go_back),
                expect="Back returns to the sidebar destination and its menu reopens the sidebar",
            ))

    for route, metadata in routes.items():
        checks.append(contract(
            "deep-link", route=route, runnable=not metadata["dynamic"],
            parametersRequired=metadata["dynamic"],
            expect="a direct entry resolves and supplies the expected header controls",
        ))
        for action in by_route[route]:
            if action["action"] in SHEET_OPENS and action.get("target"):
                interaction = reference(action)
                checks.append(contract(
                    "sheet-dismiss", route=route, interaction=interaction, target=action["target"],
                    runnable=bool(interaction["selector"] and not metadata["dynamic"]),
                    expect="the sheet can be dismissed and the source screen remains usable",
                ))
    return {"schema": SCHEMA, "checks": checks, "risks": risks}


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
