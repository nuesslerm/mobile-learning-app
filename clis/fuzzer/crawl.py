"""Persist the frontier of a breadth-first crawl of a disposable fixture."""

import fcntl
import json
from time import monotonic
from urllib.parse import urlparse

from . import checkpoints, coverage
from .driver import DriverError, literal_selector
from .paths import _write, normalize

SCHEMA = "fuzzer-crawl-graph/1"
GESTURES = {"back", "dismiss", "scroll"}


def catalog_fixture(path, name):
    catalog = json.loads(path.read_text())
    if not isinstance(catalog, dict) or not isinstance(catalog.get("fixtures"), list):
        raise ValueError("A crawl catalog requires a list of fixtures")
    matches = [fixture for fixture in catalog["fixtures"]
               if isinstance(fixture, dict) and fixture.get("id") == name]
    if len(matches) != 1:
        raise ValueError(f"Expected one fixture named {name!r}")
    return matches[0]


def validate_fixture(fixture):
    if not isinstance(fixture, dict):
        raise ValueError("A crawl fixture must be an object")
    if not isinstance(fixture.get("id"), str) or not fixture["id"]:
        raise ValueError("A crawl fixture requires an id")
    reset = urlparse(fixture.get("reset", ""))
    if not reset.scheme or not (reset.netloc or reset.path):
        raise ValueError("A crawl fixture requires an absolute reset URL")
    actions = fixture.get("actions")
    if not isinstance(actions, list) or not actions:
        raise ValueError("Declare the actions that are safe in this resettable fixture")
    for action in actions:
        if not isinstance(action, dict):
            raise ValueError("Every crawl action must be an object")
        verb = action.get("verb")
        if verb == "tap-on":
            if set(action) != {"verb", "strategy", "selector"} or action["strategy"] not in ("id", "text"):
                raise ValueError("A tap requires an id or text strategy and an exact selector")
            if not isinstance(action["selector"], str) or not action["selector"].strip():
                raise ValueError("A tap selector must be nonempty")
        elif verb == "scroll":
            if set(action) != {"verb", "from", "to"} or any(
                not isinstance(action[key], list) or len(action[key]) != 2 or
                any(type(point) is not int or point < 0 for point in action[key])
                for key in ("from", "to")
            ):
                raise ValueError("A scroll requires two nonnegative viewport coordinate pairs")
        elif verb not in GESTURES or set(action) != {"verb"}:
            raise ValueError(f"Unsupported crawl action {verb!r}")


def action_key(action):
    label = action.get("selector", action["verb"])
    return f"{label[:160]}:{checkpoints.stable_key(action)}"


def controls(observation, actions):
    if isinstance(observation, list):
        rows = observation
    else:
        rows = observation.get("elements", observation.get("dom", []))
    visible = [row for row in rows if row.get("enabled", True) and row.get("visible", True)]
    discovered = {}
    for action in actions:
        verb = action["verb"]
        if verb == "tap-on":
            keys = ("AXUniqueId", "id") if action["strategy"] == "id" else ("AXLabel", "label", "text", "name")
            matches = [row for row in visible if action["selector"] in [row.get(key) for key in keys]]
            if len(matches) != 1:
                continue
        if verb == "dismiss" and not any(
            row.get("AXLabel") == "Sheet Grabber" or row.get("role") in ("dialog", "alertdialog")
            for row in visible
        ):
            continue
        key = action_key(action)
        discovered[key] = key
    return dict(sorted(discovered.items()))


def perform(driver, action, observation):
    verb = action["verb"]
    if verb == "tap-on":
        name = action["selector"]
        driver.tap(action["strategy"], literal_selector(name))
    else:
        driver.gesture(action, observation)


class Crawl:
    def __init__(self, driver, store, fixture, platform, build, path):
        self.driver = driver
        self.store = store
        self.fixture = fixture
        self.platform = platform
        self.actions = {action_key(action): action for action in fixture["actions"]}
        self.path = path
        self.graph = (
            json.loads(self.path.read_text()) if self.path.is_file() else
            {"schema": SCHEMA, "fixture": fixture["id"], "platform": platform, "build": build,
             "start": None, "actions": self.actions, "screens": {}, "observations": {}, "blocked": {}}
        )
        if self.graph.get("schema") != SCHEMA:
            raise ValueError("Unsupported crawl graph schema")

    def read(self):
        deadline = monotonic() + 5
        last = None
        while monotonic() < deadline:
            observation = self.driver.observe_for_path()
            offered = controls(observation, self.fixture["actions"])
            state = checkpoints.stable_key([self.platform, normalize(self.platform, observation), sorted(offered)])
            if state == last:
                self.live = observation
                coverage.observe(self.graph["screens"], state, offered)
                digest = self.store.observe(self.platform, observation)
                self.graph["observations"].setdefault(state, digest)
                return state, offered
            last = state
        raise DriverError("crawl", "Screen hierarchy did not settle")

    def apply(self, key):
        perform(self.driver, self.actions[key], self.live)

    def advance(self, budget):
        self.driver.open(self.fixture["reset"])
        root, _ = self.read()
        if self.graph["start"] not in (None, root):
            raise DriverError("crawl", "Fixture reset produced a different starting checkpoint")
        self.graph["start"] = root
        _write(self.path, self.graph)

        for _ in range(budget):
            blocked = {(state, key): 2 for state, actions in self.graph["blocked"].items() for key in actions}
            task = coverage.frontier(self.graph["screens"], root, blocked)
            if task is None:
                break
            state, key, route = task
            try:
                self.driver.open(self.fixture["reset"])
                if route:
                    checkpoints.restore_route(route, self.read, self.apply, lambda: None, max_steps=len(route))
                current, offered = self.read()
                if current != state or key not in offered:
                    raise DriverError("checkpoint", "Selected action is unavailable on the restored screen")
                self.apply(key)
                target, _ = self.read()
            except (checkpoints.CheckpointError, DriverError) as error:
                self.graph["blocked"].setdefault(state, {})[key] = str(error)
            else:
                self.graph["screens"][state][key][target] = self.graph["observations"][target]
            _write(self.path, self.graph)

        screens = self.graph["screens"]
        attempted = sum(bool(outcomes) for actions in screens.values() for outcomes in actions.values())
        blocked = sum(map(len, self.graph["blocked"].values()))
        return {"graph": str(self.path), "coverage": {
            "states": len(screens), "attempted": attempted, "blocked": blocked,
            "pending": sum(map(len, screens.values())) - attempted - blocked,
        }}


def run(driver, store, fixture, *, platform, build, budget):
    validate_fixture(fixture)
    if not build or budget < 1:
        raise ValueError("Supply a build identity and a positive action budget")
    key = checkpoints.stable_key([platform, build, fixture])
    path = store.directory / "crawls" / f"{key}.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.with_suffix(".lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise DriverError("crawl", "This fixture and build already have an active crawl") from error
        return Crawl(driver, store, fixture, platform, build, path).advance(budget)
