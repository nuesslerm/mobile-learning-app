"""Persist and replay checkpoints of a disposable fixture."""

from collections import Counter
import fcntl
from functools import partial
import json
from pathlib import Path
import re
from time import monotonic
from urllib.parse import urlparse

from . import checkpoints, coverage, identity, interaction_history
from .driver import DriverError, HarnessTimeout, literal_selector
from .paths import _write
from .app_console import FixtureConsole
from .tracing import GoalTrace, performance_endpoint, with_run_id
from .validators import Cursor, Validation

SCHEMA = "fuzzer-crawl-graph/2"
GESTURES = {"back", "dismiss", "scroll"}
TARGETED_GESTURES = {"swipe", "draw-strokes-on"}
BACK_TARGET = {"strategy": "text", "selector": "Back"}
BROWSER_TAP_ROLES = {"button", "checkbox", "link", "menuitem", "menuitemcheckbox",
                     "menuitemradio", "option", "radio", "switch", "tab", "treeitem"}
MASCOT_TRANSITION_POSES = {"AgentMascot-pose-dangling", "AgentMascot-pose-landing"}

class RestoreInterrupted(Exception):
    pass


def mascot_pose_markers(observation):
    dom = observation.get("dom", ()) if isinstance(observation, dict) else ()
    return {row["id"] for row in dom if row.get("visible", True)
            and (row.get("id") or "").startswith("AgentMascot-pose-")}


def catalog_fixture(path, name):
    catalog = json.loads(path.read_text())
    if not isinstance(catalog, dict) or not isinstance(catalog.get("fixtures"), list):
        raise ValueError("A crawl catalog requires a list of fixtures")
    matches = [fixture for fixture in catalog["fixtures"]
               if isinstance(fixture, dict) and fixture.get("id") == name]
    if len(matches) != 1:
        raise ValueError(f"Expected one fixture named {name!r}")
    return matches[0]


def validate_scroll(action):
    if not isinstance(action, dict) or set(action) != {"verb", "from", "to"} or action["verb"] != "scroll" or any(
        not isinstance(action[key], list) or len(action[key]) != 2 or
        any(type(point) is not int or point < 0 for point in action[key])
        for key in ("from", "to")
    ):
        raise ValueError("A scroll requires two nonnegative viewport coordinate pairs")


def validate_swipe(action):
    required = {"verb", "strategy", "selector", "to"}
    if (not isinstance(action, dict) or not required <= set(action) <= required | {"duration", "within"}
            or action["verb"] != "swipe" or action["strategy"] not in ("id", "text")
            or not isinstance(action["selector"], str) or not action["selector"].strip()
            or not isinstance(action["to"], list) or len(action["to"]) != 2
            or any(type(point) is not int or not 1 <= point <= 99 for point in action["to"])
            or type(action.get("duration", 400)) is not int
            or not 100 <= action.get("duration", 400) <= 5000):
        raise ValueError("A swipe requires an exact selector, viewport percentages from 1 to 99, and optional duration in ms")
    if "within" in action and (not isinstance(action["within"], str)
            or not re.fullmatch(r"[a-zA-Z0-9_-]+", action["within"])
            or action["strategy"] != "id" or not re.fullmatch(r"[a-zA-Z0-9_-]+", action["selector"])):
        raise ValueError("A scoped swipe requires simple exact test IDs for its handle and containing element")


def validate_fixture(fixture):
    if not isinstance(fixture, dict):
        raise ValueError("A crawl fixture must be an object")
    if not isinstance(fixture.get("id"), str) or not fixture["id"]:
        raise ValueError("A crawl fixture requires an id")
    reset = urlparse(fixture.get("reset", ""))
    if not reset.scheme or not (reset.netloc or reset.path):
        raise ValueError("A crawl fixture requires an absolute reset URL")
    if "settleMs" in fixture and (type(fixture["settleMs"]) is not int or not 0 <= fixture["settleMs"] < 5000):
        raise ValueError("settleMs must be a nonnegative integer below 5000")
    ready_ids = fixture.get("routeReadyIds", {})
    if not isinstance(ready_ids, dict) or any(
        not isinstance(route, str) or not route.startswith("/") or not isinstance(ids, list) or not ids
        or not all(isinstance(item, str) and item.strip() for item in ids)
        for route, ids in ready_ids.items()
    ):
        raise ValueError("routeReadyIds must map browser route paths to nonempty lists of exact test IDs")
    if "startLandmark" in fixture and not isinstance(fixture["startLandmark"], str):
        raise ValueError("startLandmark must be text")
    if "captureTransitions" in fixture and type(fixture["captureTransitions"]) is not bool:
        raise ValueError("captureTransitions must be a boolean")
    if "terminalLandmarks" in fixture and (not isinstance(fixture["terminalLandmarks"], list)
            or not all(isinstance(item, str) for item in fixture["terminalLandmarks"])):
        raise ValueError("terminalLandmarks must list screen names")
    group = fixture.get("coverageGroup")
    if group is not None and (not isinstance(group, str) or not group.strip()):
        raise ValueError("coverageGroup must be nonempty text")
    revision = fixture.get("coverageRevision")
    if revision is not None and (not isinstance(revision, str) or not revision.strip()):
        raise ValueError("coverageRevision must be nonempty text")
    ignore_text = fixture.get("fingerprintIgnoreText", {})
    if not isinstance(ignore_text, dict) or set(ignore_text) - {"ids", "unlabeledFrames"} or any(
        not isinstance(values, list) or not all(isinstance(value, str) and value.strip() for value in values)
        for values in ignore_text.values()
    ):
        raise ValueError("fingerprintIgnoreText requires lists of exact IDs or unlabeled frame names")
    versions = fixture.get("interactionVersions", {})
    if not isinstance(versions, dict) or any(
        not element or not isinstance(actions, dict) or not actions or any(
            not isinstance(version, str) or not version.strip() for version in actions.values()
        ) for element, actions in versions.items()
    ):
        raise ValueError("interactionVersions must map element IDs to action version strings")
    journeys = fixture.get("journeys", {})
    if not isinstance(journeys, dict) or any(
        not name.strip() or not isinstance(plan, str) or not plan.strip() for name, plan in journeys.items()
    ):
        raise ValueError("journeys must map names to validation plan files")
    actions = fixture.get("actions", [])
    for field, validator in (("checkpointScrolls", validate_scroll), ("checkpointSwipes", validate_swipe)):
        gestures = fixture.get(field, {})
        if not isinstance(gestures, dict) or any(
            not isinstance(screen, str) or not re.fullmatch(r"[a-f0-9]{64}", screen) or not isinstance(items, list)
            for screen, items in gestures.items()
        ):
            raise ValueError(f"{field} must map exact screen fingerprints to lists of gestures")
        for items in gestures.values():
            for action in items:
                validator(action)
    prefixes = fixture.get("discover", [])
    preferred = fixture.get("preferActionPrefixes", [])
    browser_ids = fixture.get("discoverBrowserIds", [])
    visible = fixture.get("discoverVisible", False)
    excluded = fixture.get("excludeLabels", [])
    if type(visible) is not bool:
        raise ValueError("discoverVisible must be a boolean")
    if not isinstance(excluded, list) or not all(isinstance(item, str) and item for item in excluded):
        raise ValueError("excludeLabels must list exact labels")
    if not isinstance(prefixes, list) or not all(isinstance(prefix, str) and prefix for prefix in prefixes):
        raise ValueError("discover requires a list of safe test-ID prefixes")
    if not isinstance(preferred, list) or not all(isinstance(prefix, str) and prefix for prefix in preferred):
        raise ValueError("preferActionPrefixes requires an ordered list of selectors or prefixes")
    if not isinstance(browser_ids, list) or not all(isinstance(pattern, str) and pattern for pattern in browser_ids):
        raise ValueError("discoverBrowserIds requires a list of test-ID patterns")
    try:
        for pattern in browser_ids:
            re.compile(pattern)
    except re.error as error:
        raise ValueError(f"Invalid discoverBrowserIds pattern: {error}") from error
    if not isinstance(actions, list) or not (actions or prefixes or visible or browser_ids):
        raise ValueError("Declare actions, safe test-ID prefixes, or visible discovery in this fixture")
    for action in actions:
        if not isinstance(action, dict):
            raise ValueError("Every crawl action must be an object")
        verb = action.get("verb")
        within = action.get("within")
        if "within" in action and (not isinstance(within, str) or not re.fullmatch(r"[a-zA-Z0-9_-]+", within)):
            raise ValueError("A containing element requires a simple exact test ID")
        if verb in ("tap-on", "input-text"):
            fields = {"verb", "strategy", "selector"} | ({"text"} if verb == "input-text" else set())
            allowed = fields | ({"submit", "whenEmpty"} if verb == "input-text" else {"within"})
            if not fields <= set(action) <= allowed or action["strategy"] not in ("id", "text"):
                raise ValueError(f"{verb} requires an id or text strategy and an exact selector")
            if not isinstance(action["selector"], str) or not action["selector"].strip():
                raise ValueError("A selector must be nonempty")
            if verb == "input-text" and (not isinstance(action["text"], str) or not action["text"]):
                raise ValueError("Text entry requires an exact synthetic fixture value")
            if "submit" in action and (not isinstance(action["submit"], str) or not action["submit"].strip()):
                raise ValueError("The submit control requires an exact text label")
            if "whenEmpty" in action and type(action["whenEmpty"]) is not bool:
                raise ValueError("whenEmpty requires a boolean")
        elif verb == "swipe":
            validate_swipe(action)
        elif verb == "draw-strokes-on":
            required = {"verb", "strategy", "selector", "source"}
            prompts = draw_prompts(action)
            if (not required <= set(action) <= required | {"whenText"}
                    or action["strategy"] not in ("id", "text")
                    or not isinstance(action["selector"], str) or not action["selector"].strip()
                    or action["source"] not in ("guide", "template")
                    or not isinstance(prompts, (list, tuple))
                    or not all(isinstance(text, str) and text.strip() for text in prompts)):
                raise ValueError("Drawing requires an exact selector, a guide or template, and optional visible text labels")
        elif verb == "scroll":
            validate_scroll(action)
        elif verb not in GESTURES or set(action) != {"verb"}:
            raise ValueError(f"Unsupported crawl action {verb!r}")


def action_key(action):
    label = action.get("selector", action["verb"])
    return f"{label[:160]}:{checkpoints.stable_key(action)}"


def draw_prompts(action):
    value = action.get("whenText", ())
    return (value,) if isinstance(value, str) else value


def visible_rows(observation, *, selectors=False):
    view = observation.get("dom") if selectors and isinstance(observation, dict) else None
    return [row for row in (view if view is not None else identity.rows(observation))
            if row.get("enabled", True) and row.get("visible", True)]


def matching(rows, action):
    if action["strategy"] == "normalized-id":
        return [row for row in rows if identity.normalized_selector(row.get("id")) == action["selector"]]
    keys = ("AXUniqueId", "id") if action["strategy"] == "id" else ("AXLabel", "label", "text", "name")
    found = [row for row in rows if any(row.get(key) == action["selector"] for key in keys)]
    if "within" in action:
        parents = [row["locator"] for row in rows if row.get("id") == action["within"] and row.get("locator")]
        if len(parents) != 1:
            return []
        found = [row for row in found if row.get("locator", "").startswith(parents[0] + " > ")]
    if action["strategy"] != "text" or len(found) < 2:
        return found
    locations = [row["locator"].rpartition(" :: ") for row in found if row.get("locator")]
    return [row for row in found if not row.get("locator")
            or not covered_by_descendant(row["locator"], locations)]


def covered_by_descendant(locator, locations):
    frame, _, path = locator.rpartition(" :: ")
    return any(other_frame == frame and other_path.startswith(path + " > ")
               for other_frame, _, other_path in locations)


def is_control(row):
    return row.get("role") in ("button", "link", "tab", "menuitem", "switch", "checkbox") or (
        row.get("type") in ("XCUIElementTypeButton", "XCUIElementTypeLink", "XCUIElementTypeSwitch")
        or row.get("class") in ("android.widget.Button", "android.widget.Switch", "android.widget.CheckBox")
    )


def browser_actions(observation, selectable, excluded, registered):
    for row in observation.get("accessibility", []):
        label = row.get("name")
        if row.get("role") not in BROWSER_TAP_ROLES or label in excluded:
            continue
        if row.get("id") in registered:
            yield registered[row["id"]]
            continue
        for strategy, selector in (("id", row.get("id")), ("text", label)):
            if not identity.stable_selector(selector):
                continue
            action = {"verb": "tap-on", "strategy": strategy, "selector": selector}
            if len(matching(selectable, action)) == 1:
                yield action
                break


def controls(observation, actions, prefixes, platform, *, discover_visible=False, exclude_labels=(), browser_ids=()):
    visible = visible_rows(observation)
    selectable = visible_rows(observation, selectors=True)
    browser_id_counts = Counter(row.get("id") for row in selectable) if platform == "browser" and prefixes else {}
    registered = {}
    if platform == "browser" and browser_ids:
        for row in selectable:
            selector = row.get("id")
            if not isinstance(selector, str) or not any(pattern.fullmatch(selector) for pattern in browser_ids):
                continue
            alias = identity.normalized_selector(selector)
            if not alias and not identity.stable_selector(selector):
                continue
            action = {"verb": "tap-on", "strategy": "normalized-id" if alias else "id", "selector": alias or selector}
            if len(matching(selectable, action)) == 1:
                registered[selector] = action
    found = {}
    for action in actions:
        verb = action["verb"]
        if "within" in action and platform != "browser":
            continue
        if verb in ("tap-on", "input-text") and not matching(selectable, action):
            continue
        if verb == "swipe" and (platform != "browser" or len(matching(selectable, action)) != 1):
            continue
        if verb == "draw-strokes-on":
            if platform not in ("browser", "android") or len(matching(selectable, action)) != 1:
                continue
            if not all(matching(selectable, {"strategy": "text", "selector": prompt}) for prompt in draw_prompts(action)):
                continue
        if verb == "back" and platform != "android" and len(matching(selectable, BACK_TARGET)) != 1:
            continue
        if verb == "dismiss" and not any(
            row.get("AXLabel") == "Sheet Grabber" or row.get("role") in ("dialog", "alertdialog")
            for row in visible
        ):
            continue
        found[action_key(action)] = action
    for row in visible:
        selector = row.get("AXUniqueId") or row.get("id")
        if not (is_control(row) and isinstance(selector, str) and selector.startswith(prefixes)):
            continue
        if selector in registered:
            action = registered[selector]
        elif identity.stable_selector(selector) and browser_id_counts.get(selector, 0) <= 1:
            action = {"verb": "tap-on", "strategy": "id", "selector": selector}
        else:
            label = row.get("AXLabel") or row.get("name") or row.get("label") or row.get("text")
            if not identity.stable_selector(label):
                continue
            action = {"verb": "tap-on", "strategy": "text", "selector": label}
            if len(matching(selectable, action)) != 1:
                continue
        found.setdefault(action_key(action), action)
    if discover_visible:
        for action in browser_actions(observation, selectable, exclude_labels, registered):
            found.setdefault(action_key(action), action)
    for action in registered.values():
        found.setdefault(action_key(action), action)
    return dict(sorted(found.items()))


def reachable_text_locator(action, targets):
    if (action["verb"] != "tap-on" or action["strategy"] != "text" or len(targets) < 2
            or any(type(row.get("hitReachable")) is not bool for row in targets)):
        return None
    reachable = [row for row in targets if row["hitReachable"]]
    if len(reachable) == 1 and reachable[0].get("frame") == "app":
        row, = reachable
        markup = row.get("html") or ""
        role = re.search(r' role="([^"]+)"', markup)
        interactive = ((role and role.group(1) in BROWSER_TAP_ROLES)
                       or re.match(r"<(?:a|button|input|label|select|summary|textarea)[ >]", markup))
        locator = row.get("locator")
        if interactive and locator and locator.startswith(":root > ") and " :: " not in locator:
            return locator


def deferred_actions(observation, actions):
    selectable = visible_rows(observation, selectors=True)
    deferred = []
    for key, action in actions.items():
        if action["verb"] not in TARGETED_GESTURES | {"tap-on", "input-text", "back"}:
            continue
        targets = matching(selectable, BACK_TARGET if action["verb"] == "back" else action)
        reachable = "gestureReachable" if action["verb"] in TARGETED_GESTURES else "hitReachable"
        if reachable_text_locator(action, targets):
            continue
        if len(targets) != 1 or targets[0].get(reachable, targets[0].get("hitReachable")) is False:
            deferred.append(key)
    return deferred


def perform(driver, action, observation):
    verb = action["verb"]
    if verb in ("tap-on", "input-text"):
        name = action["selector"]
        targets = matching(visible_rows(observation, selectors=True), action)
        if locator := reachable_text_locator(action, targets):
            return driver.tap("text", literal_selector(name), css=locator)
        if len(targets) != 1:
            raise DriverError("crawl", f"Selector {name!r} is missing or ambiguous")
        strategy = action["strategy"]
        if strategy == "normalized-id":
            strategy, name = "id", targets[0]["id"]
        if "within" in action:
            driver.tap(strategy, literal_selector(name), within=action["within"])
        else:
            driver.tap(strategy, literal_selector(name))
        if verb == "input-text":
            driver.enter_text(action["text"])
            if "submit" in action:
                driver.tap("text", literal_selector(action["submit"]))
    else:
        driver.gesture(action, observation)


class Crawl:
    def __init__(self, driver, store, fixture, platform, build, path, previous, choose, journey, dataset=None, trace=None):
        self.driver = driver
        self.store = store
        self.dataset = dataset
        self.trace = trace or GoalTrace(None, platform)
        self.console = None
        self.fixture = fixture
        self.platform = platform
        self.projection = identity.Projection(fixture.get("state"))
        self.landmarks = fixture.get("landmarks", {})
        if not isinstance(self.landmarks, dict) or not all(
            isinstance(label, str) and label for label in self.landmarks.values()
        ):
            raise ValueError("Fixture landmarks must map screen names to visible labels")
        self.declared = {action_key(action): action for action in fixture.get("actions", [])}
        self.prefixes = tuple(fixture.get("discover", []))
        browser_ids = fixture.get("discoverBrowserIds", [])
        self.browser_ids = tuple(re.compile(pattern) for pattern in browser_ids)
        self.discover_visible = fixture.get("discoverVisible", False)
        self.exclude_labels = tuple(fixture.get("excludeLabels", []))
        self.ignore_text = fixture.get("fingerprintIgnoreText", {})
        self.route_ready_ids = {route: set(ids) for route, ids in fixture.get("routeReadyIds", {}).items()}
        if self.discover_visible and platform != "browser":
            raise ValueError("discoverVisible requires the browser harness")
        if self.ignore_text and platform != "browser":
            raise ValueError("fingerprintIgnoreText requires the browser harness")
        if self.route_ready_ids and platform != "browser":
            raise ValueError("routeReadyIds requires the browser harness")
        self.path = path
        self.previous = previous
        self.choose = choose
        self.journey = journey
        self.checkpoint_adjustments = []
        if journey:
            name, plan = journey
            plan_hash = checkpoints.stable_key(json.loads(plan.read_text(encoding="utf-8")))
            self.journey_key = checkpoints.stable_key([name, plan_hash])
        self.graph = (
            json.loads(self.path.read_text()) if self.path.is_file() else
            {"schema": SCHEMA, "fixture": fixture["id"], "platform": platform, "build": build,
             "start": None, "actions": dict(self.declared), "screens": {}, "observations": {}, "identities": {}, "blocked": {}, "recoveries": []}
        )
        if self.graph.get("schema") != SCHEMA:
            raise ValueError("Unsupported crawl graph schema")
        if self.graph["start"] is not None and self.graph.get("fingerprintIgnoreText", {}) != self.ignore_text:
            raise ValueError("This fixture already has a graph with a different fingerprint policy")
        if self.ignore_text:
            self.graph["fingerprintIgnoreText"] = self.ignore_text
        if self.graph.get("declaredActions", self.graph["actions"]) != self.declared or (
            self.graph["start"] is not None and (
                self.graph.get("discover", []) != list(self.prefixes)
                or self.graph.get("discoverBrowserIds", []) != browser_ids
                or self.graph.get("discoverVisible", False) != self.discover_visible
                or self.graph.get("excludeLabels", []) != list(self.exclude_labels)
            )
        ):
            raise ValueError("This build already has a graph with a different action policy")
        self.graph["declaredActions"] = self.declared
        self.graph["discover"] = list(self.prefixes)
        if browser_ids:
            self.graph["discoverBrowserIds"] = browser_ids
        self.graph["discoverVisible"] = self.discover_visible
        self.graph["excludeLabels"] = list(self.exclude_labels)
        self.checkpoint_scrolls = self.checkpoint_gestures("checkpointScrolls")
        self.checkpoint_swipes = self.checkpoint_gestures("checkpointSwipes")
        self.graph.setdefault("screenEvidence", {})
        self.graph.setdefault("deferred", {})
        self.coverage_revision = fixture.get("coverageRevision")
        self.interaction_versions = fixture.get("interactionVersions", {})
        if self.coverage_revision:
            scope = [self.coverage_revision, urlparse(fixture["reset"]).path]
            if self.graph.get("buildReuseScope", scope) != scope or (
                self.graph.get("interactionVersions", self.interaction_versions) != self.interaction_versions
            ):
                raise ValueError("Interaction definitions changed within the same build")
            self.graph["buildReuseScope"] = scope
            self.graph["interactionVersions"] = self.interaction_versions
            self.graph.setdefault("interactionScreens", {})

    def checkpoint_gestures(self, field):
        saved = self.graph.get(field, {})
        if self.platform != "browser" and (saved or self.fixture.get(field)):
            raise ValueError(f"{field} requires the browser harness")
        for screen, gestures in self.fixture.get(field, {}).items():
            saved.setdefault(screen, {}).update((action_key(action), action) for action in gestures)
        if saved:
            self.graph[field] = saved
        return saved

    def reuse_build(self, current, route):
        if self.compatible_build():
            interaction_history.reuse(self.graph, self.previous, current, route)

    def compatible_build(self):
        return (self.coverage_revision and self.previous
                and self.previous.get("buildReuseScope") == self.graph["buildReuseScope"]
                and self.previous.get("fingerprintIgnoreText", {}) == self.ignore_text)

    def coverage_peers(self):
        group = self.fixture.get("coverageGroup")
        if not group:
            self.graph.pop("coverageScope", None)
            return []
        origin = urlparse(self.fixture["reset"])
        scope = [group, origin.scheme, origin.hostname, origin.port]
        self.graph["coverageScope"] = scope
        fields = ("schema", "build", "platform", "coverageScope", "declaredActions",
                  "discover", "discoverVisible", "excludeLabels")
        peers = []
        for path in sorted(self.path.parent.glob("*.json")):
            if path == self.path:
                continue
            peer = json.loads(path.read_text(encoding="utf-8"))
            if (all(peer.get(field) == self.graph[field] for field in fields)
                    and peer.get("discoverBrowserIds", []) == self.graph.get("discoverBrowserIds", [])
                    and peer.get("checkpointScrolls", {}) == self.checkpoint_scrolls
                    and peer.get("checkpointSwipes", {}) == self.checkpoint_swipes
                    and peer.get("fingerprintIgnoreText", {}) == self.ignore_text):
                peers.append(peer)
        return peers

    def available_inputs(self, observation, actions):
        guarded = {(action["strategy"], action["selector"]) for action in actions.values() if action.get("whenEmpty")}
        selectable = visible_rows(observation, selectors=True) if guarded and self.platform == "browser" else ()
        empty = set()
        for strategy, selector in guarded:
            matches = matching(selectable, {"strategy": strategy, "selector": selector}) if strategy == "id" else ()
            is_empty = matches[0].get("inputEmpty") if len(matches) == 1 else None
            if type(is_empty) is not bool:
                field = self.driver.element(strategy, literal_selector(selector))
                is_empty = bool(field and field.get("text") == "")
            if is_empty:
                empty.add((strategy, selector))
        return {key: action for key, action in actions.items()
                if not action.get("whenEmpty") or (action["strategy"], action["selector"]) in empty}

    def read(self, *, settle_mascot=False):
        deadline = None
        last = None
        stable_since = None
        missing_ready_ids = set()
        settle = self.fixture.get("settleMs", 0) / 1000
        while deadline is None or monotonic() < deadline:
            observation = self.trace.call("hierarchy", self.driver.observe_for_path)
            if deadline is None:
                deadline = monotonic() + 5
            if self.route_ready_ids and isinstance(observation, dict):
                route = observation.get("route")
                required = self.route_ready_ids.get(route)
                missing_ready_ids = required - {row.get("id") for row in observation.get("dom", ())
                                                if row.get("visible", True)} if required else set()
                if missing_ready_ids:
                    last = None
                    continue
            actions = controls(observation, self.declared.values(), self.prefixes, self.platform,
                               discover_visible=self.discover_visible, exclude_labels=self.exclude_labels,
                               browser_ids=self.browser_ids)
            actions = self.available_inputs(observation, actions)
            state, identity_fields = identity.identify(
                self.platform, observation, actions, self.landmarks, self.projection.read(),
                recorded=self.graph["identities"], ignore_text=self.ignore_text,
            )
            now = monotonic()
            if settle_mascot and mascot_pose_markers(observation) & MASCOT_TRANSITION_POSES:
                last = None
                continue
            if state == last and now - stable_since >= settle:
                # Extra gestures are offered after fingerprinting their source checkpoint.
                actions.update(self.checkpoint_scrolls.get(state, {}))
                if swipes := self.checkpoint_swipes.get(state):
                    actions.update(controls(observation, swipes.values(), (), self.platform))
                offered = {key: key for key in actions}
                self.live = observation
                self.checkpoint = (state, offered)
                self.graph["actions"].update(actions)
                coverage.observe(self.graph["screens"], state, offered)
                if self.platform == "browser":
                    hidden = deferred_actions(observation, actions)
                    if hidden:
                        self.graph["deferred"][state] = hidden
                    else:
                        self.graph["deferred"].pop(state, None)
                    self.retry_scoped_taps(state, observation, actions)
                digest = self.store.observe(self.platform, observation)
                self.graph["observations"].setdefault(state, digest)
                self.graph["identities"][state] = identity_fields
                if self.coverage_revision:
                    interactions, control_ids = interaction_history.mark(
                        visible_rows(observation, selectors=True), actions, self.interaction_versions,
                        matching, identity.element,
                    )
                    self.graph["interactionScreens"][state] = {
                        "anchor": identity.interaction_anchor(self.platform, observation, identity_fields, control_ids),
                        "actions": interactions,
                    }
                    self.graph.get("inheritedCheckpoints", {}).pop(state, None)
                if self.fixture.get("screenshots") and state not in self.graph["screenEvidence"]:
                    self.graph["screenEvidence"][state] = self.screen_evidence(state)
                return state, offered
            if last != state:
                last = state
                stable_since = now
        if missing_ready_ids:
            raise DriverError("crawl", f"Route {route!r} did not render {', '.join(sorted(missing_ready_ids))}")
        raise DriverError("crawl", "Screen hierarchy did not settle")

    def retry_scoped_taps(self, state, observation, actions):
        blocked = self.graph["blocked"].get(state)
        if not blocked:
            return
        selectable = visible_rows(observation, selectors=True)
        for key, error in list(blocked.items()):
            action = actions.get(key)
            if (action and error == f"crawl: Selector {action.get('selector')!r} is missing or ambiguous"
                    and reachable_text_locator(action, matching(selectable, action))):
                history = self.graph.setdefault("historicalActionFailures", {})
                history.setdefault(state, {})[key] = blocked.pop(key)

    def apply(self, key):
        if self.console is not None:
            self.console.capture()
        action = self.graph["actions"][key]
        with self.trace.span("action") as fields:
            fields["fuzzer.action"] = action["verb"]
            perform(self.driver, action, self.live)

    def is_browser_mascot_swipe(self, key):
        action = self.graph["actions"][key]
        return self.platform == "browser" and (
            action["verb"], action.get("strategy"), action.get("selector")
        ) == ("swipe", "id", "AgentMascot")

    def discover_action(self, key):
        self.apply(key)
        return self.read(settle_mascot=self.is_browser_mascot_swipe(key))

    def reader_after_checkpoint_action(self, step):
        if self.platform == "browser":
            outcomes = self.graph["screens"].get(step["screen"], {}).get(step["target"], {})
            wait = outcomes.get(step["nextScreen"], {}).get("settleVisible")
            if wait is not None:
                if not isinstance(wait, dict):
                    raise checkpoints.CheckpointError("Invalid recorded visibility wait")
                marker, timeout = wait.get("id"), wait.get("timeoutMs")
                if not isinstance(marker, str) or not marker or type(timeout) is not int or not 0 < timeout <= 360000:
                    raise checkpoints.CheckpointError("Invalid recorded visibility wait")
                return partial(self.read_after_visibility_wait, step, marker, timeout)
        if self.is_browser_mascot_swipe(step["target"]):
            observation = self.saved_observation(step["nextScreen"])
            poses = mascot_pose_markers(observation["elements"]) if observation else set()
            if poses and not poses & MASCOT_TRANSITION_POSES:
                return partial(self.read, settle_mascot=True)
        return self.read

    def read_after_visibility_wait(self, step, marker, timeout):
        target = step["nextScreen"]
        result = self.read()
        if result[0] == target:
            return result
        self.trace.call("checkpoint.wait_visible", partial(
            self.driver.assert_visible, "id", literal_selector(marker), timeout_ms=timeout,
        ))
        result = self.read()
        if result[0] != target:
            raise checkpoints.CheckpointDrift(step, result[0])
        return result

    def restore(self, route, required_action=None, *, exact=False, known_viewports=False, stop_requested=None):
        def replay_action(key):
            if stop_requested is not None and stop_requested():
                raise RestoreInterrupted
            self.apply(key)

        return checkpoints.restore_route(route, self.read, replay_action, lambda: None, max_steps=len(route),
                                         equivalent=None if exact else self.same_browser_checkpoint,
                                         required_action=required_action,
                                         settled_alternate=self.known_viewport if known_viewports else None,
                                         reader_after=self.reader_after_checkpoint_action)

    def restore_frontier(self, state, key, route, live_route, root, blocked, exact=False, *,
                         skipped_outcomes=(), stop_requested=None):
        screens = self.graph["screens"]
        walk = partial(coverage.walks, screens, skipped_outcomes=skipped_outcomes)
        known_viewports = exact and not (self.fixture.get("mimicTrace") or self.fixture.get("captureTransitions"))
        restore = partial(self.restore, required_action=key, exact=exact, known_viewports=known_viewports,
                          stop_requested=stop_requested)
        prefer_scrolls = known_viewports and self.platform == "browser" and self.journey is None
        route = next((candidate for screen, candidate, _ in walk(root, blocked)
                      if screen == state and len(candidate) < len(route)), route)
        if prefer_scrolls:
            route = self.prefer_checkpoint_scrolls(route, blocked, skipped_outcomes)
        if live_route is not None and self.journey is None:
            suffix = next((candidate for screen, candidate, _ in walk(self.checkpoint[0], blocked)
                           if screen == state and 0 < len(candidate) <= len(route)), None)
            if suffix:
                if prefer_scrolls:
                    suffix = self.prefer_checkpoint_scrolls(suffix, blocked, skipped_outcomes)
                try:
                    return restore(suffix), [*live_route, *suffix]
                except (checkpoints.CheckpointError, DriverError) as error:
                    if known_viewports and isinstance(error, checkpoints.CheckpointDrift) and error.observed_route:
                        error.observed_route = [*live_route, *error.observed_route]
                        if self.viewport_alternative(error, root):
                            raise
                    self.checkpoint_adjustments.append({"expected": state, "observed": self.checkpoint[0],
                                                        "reason": "live-route-reset", "error": str(error)})
        self.reset()
        return (restore(route) if route else self.read()[0]), route

    def prefer_checkpoint_scrolls(self, route, blocked, skipped_outcomes):
        if not self.checkpoint_scrolls:
            return route
        preferred = []
        for step in route:
            source, key, destination = (step[field] for field in ("screen", "target", "nextScreen"))
            scoped = self.checkpoint_scrolls.get(source, {})
            if scoped and key not in scoped and self.graph["actions"][key]["verb"] == "scroll":
                actions = self.graph["screens"][source]
                alternate = next((candidate for candidate in scoped
                                  if blocked.get((source, candidate), 0) < 2
                                  and (source, candidate, destination) not in skipped_outcomes
                                  and destination in actions.get(candidate, {})), None)
                if alternate:
                    step = {**step, "target": alternate}
            preferred.append(step)
        return preferred

    def viewport_alternative(self, error, root):
        route = error.observed_route
        if route and route[0]["screen"] == root and self.is_viewport_change(error.step, error.observed):
            return route

    def known_viewport(self, step, observed):
        return (observed in self.graph["screens"][step["screen"]][step["target"]]
                and self.is_viewport_change(step, observed))

    def is_viewport_change(self, step, observed):
        if self.platform != "browser":
            return False
        action = self.graph["actions"][step["target"]]
        if action["verb"] == "scroll":
            return True
        if (action["verb"], action.get("strategy")) != ("swipe", "id"):
            return False
        screens = self.graph["identities"]
        source = screens.get(step["screen"], {})
        return bool(source.get("route")) and source == screens.get(step["nextScreen"]) == screens.get(observed)

    def saved_observation(self, expected):
        digest = self.graph["observations"].get(expected)
        if not digest:
            return None
        saved = self.store.directory / "observations" / f"{digest}.json"
        return json.loads(saved.read_text()) if saved.is_file() else (
            self.dataset.observation(digest) if self.dataset is not None else None)

    def same_browser_checkpoint(self, step, observed):
        expected = step["nextScreen"]
        semantic = self.graph["identities"].get(expected)
        if (self.platform != "browser" or not semantic or not semantic["route"]
                or semantic != self.graph["identities"][observed]):
            return False
        record = self.saved_observation(expected)
        if not record:
            return False
        match = identity.browser_view_match(record["elements"], self.live,
                                            after_scroll=self.graph["actions"][step["target"]]["verb"] == "scroll",
                                            ignore_text=self.ignore_text)
        if not match:
            return False
        self.checkpoint_adjustments.append({"expected": expected, "observed": observed, "reason": match})
        return True

    def reset(self):
        if self.journey:
            self.validation = Validation(self.journey[1])
        self.projection.mark()
        url = with_run_id(self.fixture["reset"], self.trace.run_id) if self.platform == "browser" else self.fixture["reset"]
        self.trace.call("reset", lambda: self.driver.open(url))
        if self.fixture.get("startLandmark"):
            self.driver.assert_visible("text", literal_selector(self.fixture["startLandmark"]))

    def screen_evidence(self, target):
        record = {"observation": self.graph["observations"][target],
                  "state": self.graph["identities"][target]["state"]}
        if self.fixture.get("screenshots"):
            record.update(self.capture_screenshot(target))
        return record

    def capture_screenshot(self, name):
        directory = self.store.directory / "crawl-screenshots" / self.path.stem
        directory.mkdir(parents=True, exist_ok=True)
        file = directory / f"{name}.png"
        try:
            if not file.exists():
                self.driver.screenshot(file.resolve())
            return {"screenshot": str(file.relative_to(self.store.directory))}
        except DriverError as error:
            return {"screenshotError": str(error)}

    def evidence(self, route, target, cursor):
        record = {**self.screen_evidence(target), "route": route}
        if cursor:
            record["mimic"] = [
                {field: event[field] for field in ("kind", "method", "route", "exchange", "status", "seq")
                 if field in event}
                for event in cursor.events()
                if event.get("kind") in ("http.request", "http.response")
            ]
        return record

    def replay(self, destination, route=None):
        if route is None and self.journey:
            saved = self.graph.get("journeys", {}).get(self.journey_key)
            if saved and saved["screen"] == destination:
                route = saved["route"]
        if route is None:
            route = next((route for screen, route, _ in coverage.walks(
                self.graph["screens"], self.graph["start"], {}
            ) if screen == destination), None)
        if route is None or (route and (route[0]["screen"], route[-1]["nextScreen"]) != (self.graph["start"], destination)):
            raise DriverError("replay", "No verified route reaches that screen")
        self.reset()
        started = monotonic()
        try:
            if route:
                self.restore(route)
            elif self.read()[0] != destination:
                raise DriverError("replay", "Fixture reset produced a different starting checkpoint")
        except checkpoints.CheckpointError as error:
            if isinstance(error, checkpoints.CheckpointDrift):
                step = error.step
                outcomes = self.graph["screens"][step["screen"]][step["target"]]
                if not (error.observed in outcomes and self.viewport_alternative(error, self.graph["start"])):
                    self.invalidate_replay_step(error)
            if self.journey:
                self.save_replay(destination, route, started, {"met": False, "error": str(error)})
            raise DriverError("replay", str(error)) from error
        except DriverError as error:
            if self.journey:
                self.save_replay(destination, route, started, {"met": False, "error": str(error)})
            raise
        report = {"screen": destination, "route": route, "replayedSteps": len(route)}
        if self.checkpoint_adjustments:
            report["checkpointAdjustments"] = self.checkpoint_adjustments
            _write(self.path, self.graph)
        if self.journey:
            checks = self.validation.wait(self.driver)
            report["journey"] = {"name": self.journey[0], **checks}
            report["pathDurationMs"] = self.save_replay(destination, route, started, checks)
        return report

    def recover_detached(self, destination):
        candidate = next((item for item in coverage.detached_candidates(self.graph)["candidates"]
                          if item["destination"] == destination), None)
        if candidate is None:
            raise DriverError("replay", "No archived detached witness reaches that fingerprint")
        historical = candidate["shortestWitness"]
        shorter = candidate.get("shorterApproach")
        routes = [shorter, historical] if shorter else [historical]
        started = monotonic()
        failures = []
        for route in routes:
            for attempt in (1, 2):
                self.reset()
                try:
                    self.restore(route, exact=True)
                except (checkpoints.CheckpointError, DriverError) as error:
                    evidence = {"attempt": attempt, "route": route}
                    if isinstance(error, checkpoints.CheckpointDrift):
                        evidence.update(step=error.step, observed=error.observed)
                    if route == historical:
                        if failures:
                            evidence["approachFailures"] = failures
                        if isinstance(error, DriverError) and not failures:
                            raise
                        raise DriverError("replay", str(error), evidence) from error
                    failures.append({**evidence, "error": str(error)})
                    break
            else:
                break

        step = route[-1]
        source, action = step["screen"], step["target"]
        outcomes = self.graph["screens"][source].setdefault(action, {})
        outcomes[destination] = self.evidence(route, destination, None)
        self.graph.get("replayPending", {}).get(source, {}).pop(action, None)
        report = {"screen": destination, "route": route, "replayedSteps": len(route),
                  "recoveredTransition": step, "exactResets": 2}
        if shorter:
            report["historicalWitnessSteps"] = len(historical)
        if failures:
            report["approachFailures"] = failures
        if self.journey:
            checks = self.validation.wait(self.driver)
            report["journey"] = {"name": self.journey[0], **checks}
            report["pathDurationMs"] = self.save_replay(destination, route, started, checks)
        _write(self.path, self.graph)
        return report

    def invalidate_replay_step(self, error):
        step = error.step
        state, action, target = (step[field] for field in ("screen", "target", "nextScreen"))
        outcomes = self.graph["screens"].get(state, {}).get(action, {})
        if target not in outcomes:
            return
        paths = interaction_history.dependent_routes(self.graph, state, action, target)
        journeys = self.graph.get("journeys", {})
        affected = {key: receipt for key, receipt in journeys.items()
                    if step in receipt["route"]}
        for key in affected:
            del journeys[key]
        self.graph.setdefault("replayDrift", []).append({
            "step": step, "observed": error.observed, "priorOutcomes": {target: outcomes.pop(target)},
            "journeys": affected, "paths": paths,
        })
        self.graph.setdefault("replayPending", {}).setdefault(state, {})[action] = str(error)
        if not outcomes:
            self.graph.get("shared", {}).get(state, {}).pop(action, None)
            self.graph.get("inherited", {}).get(state, {}).pop(action, None)
        _write(self.path, self.graph)

    def save_replay(self, destination, route, started, checks):
        duration = round((monotonic() - started) * 1000)
        history = self.graph.setdefault("journeyReplays", {}).setdefault(self.journey_key, [])
        receipt = {"name": self.journey[0], "screen": destination, "route": route,
                   "pathDurationMs": duration, **checks}
        history.append(receipt)
        if checks["met"]:
            self.graph.setdefault("journeys", {}).setdefault(
                self.journey_key, {name: value for name, value in receipt.items() if name != "pathDurationMs"}
            )
        _write(self.path, self.graph)
        return duration

    def investigate(self, state, failed, route):
        if self.choose is None:
            return
        try:
            self.reset()
            if route:
                self.restore(route)
            current, offered = self.read()
            choices = [key for key in offered if key != failed and not self.graph["screens"][current][key]
                       and key not in self.graph["blocked"].get(current, {})]
            if current != state or not choices:
                return
            selected = self.choose("Choose a visible fixture action to investigate after a rejected crawl action.",
                                   choices)
            if selected not in choices:
                raise DriverError("planner", "Recovery chose an unavailable fixture action")
            target, _ = self.discover_action(selected)
            reached = [*route, {"screen": current, "target": selected, "nextScreen": target}]
            self.graph["screens"][current][selected][target] = self.evidence(reached, target, None)
            self.graph["recoveries"].append({"screen": current, "failed": failed, "action": selected,
                                             "destination": target})
            if self.journey:
                return self.check_journey(target, reached)
        except (checkpoints.CheckpointError, DriverError) as error:
            self.graph["recoveries"].append({"screen": state, "failed": failed, "error": str(error)})

    def advance(self, budget, traversal, stop_requested=None):
        self.reset()
        root, _ = self.read()
        if self.graph["start"] not in (None, root):
            self.graph["stopReason"] = {"kind": "fixture-reset-drift", "expected": self.graph["start"], "observed": root}
            _write(self.path, self.graph)
            raise DriverError("crawl", "Fixture reset produced a different starting checkpoint")
        self.graph["start"] = root
        self.graph["startEvidence"] = self.screen_evidence(root)
        for state, actions in self.graph["blocked"].items():
            for key, error in list(actions.items()):
                if error.startswith("Checkpoint expected screen "):
                    self.graph.setdefault("historicalRestoreFailures", {}).setdefault(state, {})[key] = actions.pop(key)
        peers = self.coverage_peers()
        self.reuse_build(root, [])
        if peers:
            coverage.reuse_reachable(self.graph, peers, root, [])
        self.graph.pop("stopReason", None)
        _write(self.path, self.graph)

        journey_result = None
        if self.journey:
            journey_result = self.graph.get("journeys", {}).get(self.journey_key)
            if not journey_result:
                journey_result = self.check_journey(root, [])
        exact_restore = traversal in ("dfs", "ranked")
        can_resume_viewports = (self.platform == "browser" and exact_restore and not self.journey
                                and not (self.fixture.get("mimicTrace") or self.fixture.get("captureTransitions")))
        prior_deferrals = ({tuple(outcome) for outcome in self.graph.pop("viewportRestoreSweep", [])}
                           if can_resume_viewports else set())
        skipped_outcomes = prior_deferrals.copy()
        viewport_misses = Counter()
        revisit = self.graph.setdefault("replayPending", {})
        dispositions = (self.dataset.dispositions(self.path.stem)
                        if self.dataset is not None and not self.journey else ())

        def disposed_actions():
            return {(entry["screen"], entry["action"]) for entry in dispositions
                    if self.graph["observations"].get(entry["screen"]) == entry["observation"]
                    and self.graph["screens"].get(entry["screen"], {}).get(entry["action"]) == {}
                    and entry["action"] not in revisit.get(entry["screen"], {})}

        if exact_restore:
            scheduler = coverage.ranked_frontier if traversal == "ranked" else coverage.depth_frontier
            find_frontier = partial(scheduler, prefer=self.fixture.get("preferActionPrefixes", ()),
                                    skipped_outcomes=skipped_outcomes, revisit=revisit)
        else:
            find_frontier = partial(coverage.frontier, revisit=revisit)
        live_route = [] if exact_restore else None
        restore_failures = {}
        drift_attempts = Counter()
        checkpointed = False
        scroll_retry = None
        restored_viewport_outcomes = Counter()
        observed_frontier = None
        resolved_action = False
        for index in range(budget):
            if journey_result and journey_result["met"]:
                break
            if stop_requested is not None and stop_requested():
                checkpointed = True
                break
            blocked = {(state, key): 2 for state, actions in self.graph["blocked"].items() for key in actions}
            blocked.update({pair: 2 for pair in restore_failures})
            blocked.update({(state, key): 2 for state, actions in self.graph["deferred"].items()
                            for key in actions if not self.graph["screens"][state][key] or key in revisit.get(state, {})})
            blocked.update(dict.fromkeys(disposed_actions(), 2))
            task = None
            if observed_frontier:
                task = find_frontier(self.graph["screens"], observed_frontier[-1]["nextScreen"], blocked)
                if task:
                    state, key, suffix = task
                    task = state, key, [*observed_frontier, *suffix]
                observed_frontier = None
            if task is None:
                # Periodically reconsider the root so an active branch cannot starve the rest.
                if traversal == "ranked" and can_resume_viewports and live_route and index % 5 != 4:
                    task = find_frontier(self.graph["screens"], root, blocked, live_checkpoint=self.checkpoint[0])
                else:
                    task = find_frontier(self.graph["screens"], root, blocked)
            if task is None and self.graph.get("inheritedCheckpoints"):
                pending = self.graph["inheritedCheckpoints"]
                task = next(((screen, None, route)
                             for screen, route, _ in coverage.walks(self.graph["screens"], root, blocked,
                                                                    skipped_outcomes=skipped_outcomes)
                             if screen in pending and pending[screen] is None), None)
            if task is None:
                break
            state, key, route = task
            pending_timeouts = self.graph.get("pendingScrollTimeouts", {}).get(state, {})
            scroll_timeout = pending_timeouts.get(key)
            restoring = live_route is None or self.checkpoint[0] != state
            try:
                if not restoring:
                    route = live_route
                    current, offered = self.checkpoint
                else:
                    current, route = self.restore_frontier(state, key, route, live_route, root, blocked,
                                                           exact_restore, skipped_outcomes=skipped_outcomes,
                                                           stop_requested=stop_requested)
                    if stop_requested is not None and stop_requested():
                        raise RestoreInterrupted
                    _, offered = self.checkpoint
                    if not route and current != root:
                        self.graph["stopReason"] = {"kind": "fixture-reset-drift", "expected": root, "observed": current}
                        break
                if key is None:
                    self.reuse_build(current, route)
                    _write(self.path, self.graph)
                    live_route = route if exact_restore and self.checkpoint[0] == current else None
                    continue
                if current != state or key not in offered:
                    raise DriverError("checkpoint", "Selected action is unavailable on the restored screen")
                if scroll_timeout and self.checkpoint[0] != state:
                    raise DriverError("checkpoint", "Scroll retry requires the exact source checkpoint")
                if key in self.graph["deferred"].get(self.checkpoint[0], ()):
                    _write(self.path, self.graph)
                    live_route = route if exact_restore and self.checkpoint[0] == current else None
                    if self.checkpoint[0] != current:
                        restore_failures[state, key] = {"screen": state, "action": key,
                                                        "error": "Action is covered in the restored viewport"}
                    continue
                restoring = False
                trace = self.fixture.get("mimicTrace")
                cursor = Cursor.mark(Path(trace)) if trace else None
                before = {}
                if self.fixture.get("captureTransitions"):
                    image = self.capture_screenshot(checkpoints.stable_key([state, key, "before"]))
                    before = {"before" + name[0].upper() + name[1:]: path for name, path in image.items()}
                action_started = monotonic()
                target, _ = self.discover_action(key)
            except RestoreInterrupted:
                checkpointed = True
                break
            except checkpoints.CheckpointDrift as error:
                step = error.step
                pair = (step["screen"], step["target"])
                alternate = self.viewport_alternative(error, root) if exact_restore else None
                if alternate and not (self.fixture.get("mimicTrace") or self.fixture.get("captureTransitions")):
                    missed = (*pair, step["nextScreen"])
                    viewport_misses[missed] += 1
                    if viewport_misses[missed] >= 2:
                        skipped_outcomes.add(missed)
                    outcomes = self.graph["screens"][pair[0]][pair[1]]
                    if error.observed not in outcomes:
                        outcomes[error.observed] = {**self.evidence(alternate, error.observed, None),
                                                    "observedDuringRestore": True}
                        restored_viewport_outcomes[self.graph["actions"][pair[1]]["verb"]] += 1
                    observed_frontier = alternate
                    restore_failures[state, key] = {"screen": state, "action": key, "error": str(error)}
                    live_route = alternate
                    _write(self.path, self.graph)
                    continue
                self.invalidate_replay_step(error)
                drift_attempts[pair] += 1
                if drift_attempts[pair] >= 2:
                    restore_failures[pair] = {"screen": pair[0], "action": pair[1], "error": str(error)}
                live_route = None
                continue
            except (checkpoints.CheckpointError, DriverError) as error:
                if key is None:
                    self.graph["inheritedCheckpoints"][state] = str(error)
                    _write(self.path, self.graph)
                    live_route = None
                    continue
                if restoring:
                    restore_failures[state, key] = {"screen": state, "action": key, "error": str(error)}
                    live_route = None
                    continue
                if (exact_restore and isinstance(error, HarnessTimeout) and error.verb == "swipe"
                        and self.graph["actions"][key]["verb"] == "scroll" and not scroll_timeout):
                    self.graph.setdefault("pendingScrollTimeouts", {}).setdefault(state, {})[key] = str(error)
                    scroll_retry = {"screen": state, "action": key, "error": str(error)}
                    checkpointed = True
                    break
                pending_timeouts.pop(key, None)
                self.graph["blocked"].setdefault(state, {})[key] = str(error)
                resolved_action = True
                live_route = None
                journey_result = self.investigate(state, key, route) or journey_result
            else:
                reached = [*route, {"screen": state, "target": key, "nextScreen": target}]
                duration = round((monotonic() - action_started) * 1000)
                evidence = {**self.evidence(reached, target, cursor), **before, "durationMs": duration}
                if before:
                    evidence.update(self.capture_screenshot(checkpoints.stable_key([state, key, target, "after"])))
                self.graph["screens"][state][key][target] = evidence
                resolved_action = True
                if scroll_timeout:
                    pending_timeouts.pop(key)
                    self.graph["recoveries"].append({"screen": state, "failed": key, "error": scroll_timeout,
                                                     "destination": target})
                revisit.get(state, {}).pop(key, None)
                changed = self.graph.get("staleInteractions", {}).get(state, {}).get(key)
                if changed is not None:
                    changed["reverified"] = target
                self.reuse_build(target, reached)
                if peers:
                    coverage.reuse_reachable(self.graph, peers, target, reached)
                live_route = (reached if target != state else route) if exact_restore else None
                if self.journey:
                    journey_result = self.check_journey(target, reached)
            _write(self.path, self.graph)

        screens = self.graph["screens"]
        continuation = bool(checkpointed and prior_deferrals and not resolved_action)
        if can_resume_viewports and skipped_outcomes - prior_deferrals:
            blocked.update({pair: 2 for pair in restore_failures})
            continuation = find_frontier(screens, root, blocked) is not None
        if continuation:
            # Defer the exact missed outcomes while other actions remain reachable.
            self.graph["viewportRestoreSweep"] = sorted(skipped_outcomes)
        attempted = sum(bool(outcomes) for actions in screens.values() for outcomes in actions.values())
        blocked = sum(map(len, self.graph["blocked"].values()))
        disposed = disposed_actions()
        pending = sum((not outcomes or key in revisit.get(state, {})) and key not in self.graph["blocked"].get(state, {})
                      and (state, key) not in disposed
                      for state, actions in screens.items() for key, outcomes in actions.items())
        changes = None
        if self.previous:
            changes = (interaction_history.comparison(self.graph, self.previous) if self.compatible_build()
                       else compare(self.previous, self.graph))
        if changes:
            self.graph["comparison"] = changes
        self.graph["findings"] = findings(self.graph, set(self.fixture.get("terminalLandmarks", [])))
        _write(self.path, self.graph)
        report = {"graph": str(self.path), "traversal": traversal, "comparison": changes, "findings": self.graph["findings"], "coverage": {
            "states": len(screens), "attempted": attempted, "blocked": blocked,
            "pending": pending,
        }}
        if disposed:
            report["coverage"]["disposed"] = len(disposed)
        if checkpointed:
            report["checkpointed"] = True
        if scroll_retry:
            report["scrollRetry"] = scroll_retry
        for verb, count in restored_viewport_outcomes.items():
            report[f"restored{verb.title()}Outcomes"] = count
        if skipped_outcomes:
            report["deferredRestoreOutcomes"] = len(skipped_outcomes)
        if continuation:
            report["viewportContinuation"] = len(skipped_outcomes)
        if restore_failures:
            report["restoreFailures"] = list(restore_failures.values())
        if self.checkpoint_adjustments:
            report["checkpointAdjustments"] = self.checkpoint_adjustments
        deferred = sum(not screens[state][key] and key not in self.graph["blocked"].get(state, {})
                       for state, keys in self.graph["deferred"].items() for key in keys)
        if deferred:
            report["coverage"]["deferredOccluded"] = deferred
        reused = sum(map(len, self.graph.get("shared", {}).values()))
        if reused:
            report["coverage"]["sharedVerified"] = reused
        if self.coverage_revision:
            report["coverage"]["inheritedVerified"] = sum(map(len, self.graph.get("inherited", {}).values()))
            report["staleInteractions"] = self.graph.get("staleInteractions", {})
            report["inheritedCheckpoints"] = self.graph.get("inheritedCheckpoints", {})
        if journey_result:
            report["journey"] = journey_result
        if "stopReason" in self.graph:
            report["stopReason"] = self.graph["stopReason"]
        return report

    def check_journey(self, state, route):
        result = self.validation.check(self.driver)
        receipt = {"name": self.journey[0], "screen": state, "route": route, **result}
        if result["met"]:
            self.graph.setdefault("journeys", {})[self.journey_key] = receipt
        return receipt


def findings(graph, terminal):
    reviews = []
    observed = {}
    for screen, route, actions in coverage.walks(graph["screens"], graph["start"], {}):
        landmarks = set(graph["identities"][screen]["landmarks"])
        if route and actions and not landmarks & terminal and all(
            outcomes and set(outcomes) == {screen} for outcomes in actions.values()
        ):
            reviews.append({"kind": "possible-navigation-trap", "screen": screen, "route": route})
        for action, error in graph["blocked"].get(screen, {}).items():
            reviews.append({"kind": "blocked-action", "screen": screen, "action": action,
                            "route": route, "evidence": error})
        for action, outcomes in actions.items():
            if screen in outcomes and not outcomes[screen].get("mimic"):
                reviews.append({"kind": "possible-no-op", "screen": screen, "action": action,
                                "route": outcomes[screen]["route"]})
            if outcomes:
                observed.setdefault(action, []).append((screen, outcomes))
    for action, outcomes_by_screen in observed.items():
        labels = {tuple(graph["identities"][screen]["landmarks"]) for screen, _ in outcomes_by_screen}
        if len(labels) != 1 or labels == {()} or len(outcomes_by_screen) < 2:
            continue
        if len({tuple(sorted(outcomes)) for _, outcomes in outcomes_by_screen}) > 1:
            reviews.append({"kind": "inconsistent-destinations", "action": action,
                            "routes": [outcome["route"] for _, outcomes in outcomes_by_screen
                                       for outcome in outcomes.values()]})
    for destination, route, _ in coverage.walks(graph["screens"], graph["start"], {}):
        if not route or not set(graph["identities"][destination]["landmarks"]) & terminal:
            continue
        shortest = route[0]["target"]
        for action, outcomes in graph["screens"][graph["start"]].items():
            if action == shortest or graph["actions"][action]["verb"] != "tap-on":
                continue
            for neighbor in outcomes:
                if neighbor == graph["start"]:
                    continue
                alternate = next((via for screen, via, _ in coverage.walks(graph["screens"], neighbor, {})
                                  if screen == destination), None)
                if alternate and len(alternate) + 1 >= len(route) + 2:
                    first = {"screen": graph["start"], "target": action, "nextScreen": neighbor}
                    reviews.append({"kind": "possible-detour", "screen": destination,
                                    "route": [first, *alternate], "shortestRoute": route})
    return reviews


def compare(previous, current):
    old_screens = previous["screens"]
    new_screens = current["screens"]
    stale = []
    reused = 0
    displaced = set()
    if previous["start"] != current["start"]:
        displaced.add(previous["start"])
    for screen, route, actions in coverage.walks(old_screens, previous["start"], {}):
        if screen in displaced or any(step["nextScreen"] in displaced for step in route):
            for name in actions:
                stale.append({"screen": screen, "action": name, "reason": "checkpoint changed", "route": route})
            continue
        if screen not in new_screens:
            continue
        for name, old_outcomes in actions.items():
            if not old_outcomes:
                continue
            actual = new_screens[screen].get(name)
            blocked = current["blocked"].get(screen, {}).get(name)
            if actual is None or blocked or (actual and set(actual) != set(old_outcomes)):
                displaced.update(set(old_outcomes) - set(actual or {}) - {screen})
                stale.append({"screen": screen, "action": name, "reason": blocked or "transition changed",
                              "expected": sorted(old_outcomes), "actual": sorted(actual or {}), "route": route})
            elif actual:
                reused += 1
    return {"fromBuild": previous["build"], "reverified": reused, "stale": stale}


def graph_path(directory, fixture, platform, build):
    key = checkpoints.stable_key([SCHEMA, platform, build, fixture["id"]])
    return directory / "crawls" / f"{key}.json"


def run(driver, store, fixture, *, platform, build, budget, from_build=None, choose=None,
        destination=None, traversal="bfs", replay_route=None, journey=None, dataset=None, stop_requested=None,
        recover_to=None):
    validate_fixture(fixture)
    if traversal not in ("bfs", "dfs", "ranked"):
        raise ValueError("Traversal must be bfs, dfs, or ranked")
    if not build or budget < 1:
        raise ValueError("Supply a build identity and a positive action budget")
    if from_build == build:
        raise ValueError("Compare two different builds")
    path = graph_path(store.directory, fixture, platform, build)
    previous = None
    if from_build:
        source = graph_path(store.directory, fixture, platform, from_build)
        previous = dataset.graph(source.stem) if dataset is not None else None
        if previous is None:
            previous = json.loads(source.read_text())
        if previous.get("schema") != SCHEMA:
            raise ValueError("Unsupported baseline crawl graph schema")
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.with_suffix(".lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise DriverError("crawl", "This fixture and build already have an active crawl") from error
        if dataset is not None and not path.is_file():
            saved = dataset.graph(path.stem)
            if saved is not None:
                _write(path, saved)
        trace = GoalTrace(performance_endpoint(), platform, fixture=fixture["id"])
        crawler = Crawl(driver, store, fixture, platform, build, path, previous, choose, journey, dataset, trace)
        crawler.console = FixtureConsole.open(driver, fixture, trace.run_id)
        started = monotonic()
        replaying = bool(destination or recover_to)
        try:
            with trace.span("replay" if replaying else "crawl") as fields:
                if recover_to:
                    report = crawler.recover_detached(recover_to)
                elif destination:
                    report = crawler.replay(destination, replay_route)
                else:
                    report = crawler.advance(budget, traversal, stop_requested)
                fields["api.outcome"] = "passed" if report.get("journey", {}).get("met", True) else "unmet"
        except DriverError as error:
            trace.flush({"fuzzer.duration": (round((monotonic() - started) * 1000), "ms")})
            if dataset is not None and crawler.graph.get("start"):
                failure = {"ok": False, "error": str(error), "verb": error.verb,
                           "evidence": error.evidence, "durationMs": round((monotonic() - started) * 1000)}
                if recover_to:
                    dataset.record_replay(path.stem, failure)
                else:
                    dataset.save(crawler.graph, store.directory, failure, replay=replaying)
            raise
        finally:
            app_delivery = crawler.console.close() if crawler.console is not None else {}
        elapsed = round((monotonic() - started) * 1000)
        counts = {key: (value, "1") for key, value in report.get("coverage", {}).items()
                  if key in ("states", "attempted", "blocked", "pending")}
        metrics = {f"fuzzer.crawl.{key}": parts for key, parts in counts.items()}
        metrics["fuzzer.duration"] = (elapsed, "ms")
        delivery = trace.flush(metrics)
        if delivery is not None:
            report["telemetry"] = {**delivery, **app_delivery}
        if dataset is not None:
            dataset.save(crawler.graph, store.directory, {
                **report, "ok": report.get("journey", {}).get("met", True),
                "durationMs": elapsed,
            }, replay=replaying)
        return report
