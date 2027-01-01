import json
import re
import subprocess
import tempfile
import unittest
from functools import partial
from hashlib import sha256
from itertools import count
from pathlib import Path
from threading import Event
from unittest.mock import patch

from ui.application import checkpoints, crawl as workflow
from ui.infrastructure import crawl
from ui.infrastructure import crawl_document
from ui.domain import identity
from ui.infrastructure.projection import Projection
from ui.infrastructure.driver import DriverError, HarnessDriver
from ui.infrastructure.paths import PathStore


def screen(name, *buttons):
    return {"elements": [
        {"role": "heading", "text": name},
        *({"role": "button", "id": label, "text": label} for label in buttons),
    ]}


class Fixture:
    screens = {
        "start": screen("Start", "a", "b"),
        "a": screen("A", "deep"),
        "b": screen("B"),
        "deep": screen("Deep"),
    }

    def __init__(self):
        self.actions = []

    def open(self, url):
        self.current = "start"

    def observe_for_path(self):
        return self.screens[self.current]

    def tap(self, strategy, selector):
        assert strategy == "id"
        name = selector.removeprefix("^").removesuffix("$")
        self.actions.append(name)
        self.current = name


class CrawlTest(unittest.TestCase):
    def test_given_fixture_entry_actions_when_crawling_and_replaying_then_the_saved_root_is_recreated(self) -> None:
        class SidebarFixture(Fixture):
            screens = {**Fixture.screens, "start": screen("Start", "menu"), "menu": screen("Sidebar", "a")}
            assertion: tuple[str, str] | None = None

            def assert_visible(self, strategy: str, selector: str) -> None:
                self.assertion = (strategy, selector)

        fixture = {
            "id": "sidebar-entry", "reset": "http://localhost/",
            "resetActions": [
                {"verb": "tap-on", "strategy": "id", "selector": "menu"},
                {"verb": "assert-visible", "strategy": "text", "selector": "Sidebar"},
                {"verb": "tap-on", "strategy": "id", "selector": "a"},
            ],
            "actions": [{"verb": "tap-on", "strategy": "id", "selector": "deep"}],
        }
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = SidebarFixture()
            options = {"platform": "browser", "build": "test", "budget": 1}
            result = crawl.run(driver, store, fixture, **options)
            graph = json.loads(Path(result["graph"]).read_text())
            action = workflow.action_key(fixture["actions"][0])
            destination, = graph["screens"][graph["start"]][action]
            self.assertEqual(driver.actions[-3:], ["menu", "a", "deep"])
            self.assertEqual(result["coverage"]["attempted"], 1)
            driver.actions.clear()
            replay = crawl.run(driver, store, fixture, destination=destination, **options)
            self.assertEqual(replay["screen"], destination)
            self.assertEqual(replay["replayedSteps"], 1)
            self.assertEqual(driver.assertion, ("text", "^Sidebar$"))
            self.assertEqual(driver.actions, ["menu", "a", "deep"])

    def test_given_an_exact_action_disposition_when_exploring_then_other_actions_keep_their_budget(self):
        class RecordedDispositions:
            def dispositions(self, identity):
                return [disposition]

            def save(self, *args, **kwargs):
                pass

        fixture = {"id": "external-link", "reset": "http://localhost/",
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b")]}
        options = {"platform": "browser", "build": "test", "budget": 1}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = Fixture()
            initial = crawl.run(driver, store, fixture, stop_requested=lambda: True, **options)
            graph = json.loads(Path(initial["graph"]).read_text())
            disposition = {"screen": graph["start"], "action": workflow.action_key(fixture["actions"][0]),
                           "observation": graph["observations"][graph["start"]]}
            result = crawl.run(driver, store, fixture, dataset=RecordedDispositions(), **options)
            self.assertEqual(driver.actions, ["b"])
            self.assertEqual(result["coverage"]["disposed"], 1)

            disposition["observation"] = "previous-observation"
            crawl.run(driver, store, fixture, dataset=RecordedDispositions(), **options)
            self.assertEqual(driver.actions, ["b", "a"])

    def test_given_a_recorded_visibility_wait_when_replaying_then_the_destination_must_still_match(self):
        class IdleFixture(Fixture):
            screens = {**Fixture.screens, "a": screen("Idle"), "peeking": screen("Peeking")}
            delay = False
            idle_result = "a"

            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                if self.delay and self.current == "a":
                    self.current = "peeking"

            def assert_visible(self, strategy, selector, *, timeout_ms):
                self.waits.append((strategy, selector, timeout_ms))
                self.current = self.idle_result

        action = {"verb": "tap-on", "strategy": "id", "selector": "a"}
        fixture = {"id": "idle-replay", "reset": "http://localhost/", "actions": [action]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = IdleFixture()
            driver.waits = []
            options = {"platform": "browser", "build": "test", "budget": 1}
            result = crawl.run(driver, store, fixture, **options)
            path = Path(result["graph"])
            graph = json.loads(path.read_text())
            outcomes = graph["screens"][graph["start"]][workflow.action_key(action)]
            destination, = outcomes
            outcomes[destination]["settleVisible"] = {"id": "mascot.idle", "timeoutMs": 310000}
            path.write_text(json.dumps(graph))

            crawl.run(driver, store, fixture, destination=destination, **options)
            self.assertEqual(driver.waits, [])

            driver.delay = True
            with patch("ui.application.checkpoints.time.monotonic", side_effect=count()), patch("ui.application.checkpoints.time.sleep"):
                replay = crawl.run(driver, store, fixture, destination=destination, **options)
            self.assertEqual(replay["screen"], destination)
            self.assertEqual(replay["replayedSteps"], 1)
            self.assertEqual(driver.waits, [("id", r"^mascot\.idle$", 310000)])

            driver.idle_result = "b"
            with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                crawl.run(driver, store, fixture, destination=destination, **options)

    def test_given_a_detached_candidate_when_recovered_then_only_two_exact_replays_restore_its_edge(self):
        class RecoveryFixture(Fixture):
            drift = False

            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                if self.drift and self.current == "a":
                    self.current = "b"

        fixture = {"id": "detached-replay", "reset": "http://localhost/",
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep")]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = RecoveryFixture()
            options = {"platform": "browser", "build": "test", "budget": 2}
            report = crawl.run(driver, store, fixture, **options)
            path = Path(report["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            action = workflow.action_key(fixture["actions"][0])
            sibling_action = workflow.action_key(fixture["actions"][1])
            historical, = graph["screens"][start][action]
            current, = graph["screens"][start][sibling_action]
            evidence = graph["screens"][start][action].pop(historical)
            graph["screens"][start][action][current] = {"route": [
                {"screen": start, "target": action, "nextScreen": current},
            ]}
            graph["replayDrift"] = [{"priorOutcomes": {historical: evidence}}]
            previous = json.dumps(graph)
            path.write_text(previous)

            driver.drift = True
            with (patch("ui.application.checkpoints.time.monotonic", side_effect=count()),
                  patch("ui.application.checkpoints.time.sleep"),
                  self.assertRaisesRegex(DriverError, "Checkpoint expected screen")):
                crawl.run(driver, store, fixture, recover_to=historical, **options)
            self.assertEqual(path.read_text(), previous)

            driver.drift = False
            driver.actions.clear()
            result = crawl.run(driver, store, fixture, recover_to=historical, **options)
            restored = json.loads(path.read_text())
            self.assertEqual(driver.actions, ["a", "a"])
            self.assertEqual(result["recoveredTransition"], evidence["route"][-1])
            self.assertEqual(set(restored["screens"][start][action]), {current, historical})
            self.assertEqual(restored["replayDrift"], graph["replayDrift"])

    def test_given_a_shorter_approach_when_recovering_then_two_exact_resets_are_required(self):
        class RecoveryFixture(Fixture):
            screens = {**Fixture.screens, "b": screen("B", "a")}
            history_sensitive = False

            def open(self, url):
                super().open(url)
                self.visited_b = False

            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                if self.current == "b":
                    self.visited_b = True
                if self.current == "deep" and self.history_sensitive and not self.visited_b:
                    self.current = "b"

        actions = [{"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep")]
        a, b, deep = map(workflow.action_key, actions)
        fixture = {"id": "alternate-approach", "reset": "http://localhost/", "actions": actions}
        options = {"platform": "browser", "build": "test", "budget": 4}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = RecoveryFixture()
            initial = crawl.run(driver, store, fixture, **options)
            path = Path(initial["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            ready, = graph["screens"][start][a]
            intermediate, = graph["screens"][start][b]
            historical, = graph["screens"][ready][deep]
            evidence = graph["screens"][ready][deep].pop(historical)
            evidence["route"] = [
                {"screen": start, "target": b, "nextScreen": intermediate},
                {"screen": intermediate, "target": a, "nextScreen": ready},
                evidence["route"][-1],
            ]
            graph["screens"][historical]["unexplored"] = {}
            graph["replayDrift"] = [{"priorOutcomes": {historical: evidence}}]
            saved = json.dumps(graph)
            for history_sensitive, expected in (
                (False, ["a", "deep", "a", "deep"]),
                (True, ["a", "deep", "b", "a", "deep", "b", "a", "deep"]),
            ):
                with self.subTest(history_sensitive=history_sensitive):
                    path.write_text(saved)
                    driver.history_sensitive = history_sensitive
                    driver.actions.clear()
                    with (patch("ui.application.checkpoints.time.monotonic", side_effect=count()),
                          patch("ui.application.checkpoints.time.sleep")):
                        result = crawl.run(driver, store, fixture, recover_to=historical, **options)
                    self.assertEqual(driver.actions, expected)
                    self.assertEqual(result["exactResets"], 2)
                    self.assertEqual(result["replayedSteps"], 3 if history_sensitive else 2)
                    self.assertEqual(json.loads(path.read_text())["replayDrift"], graph["replayDrift"])

    def test_given_a_declared_route_control_when_the_route_shell_appears_then_only_the_rendered_screen_is_saved(self):
        class Collection(Fixture):
            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                self.remaining_shell_reads = 3

            def observe_for_path(self):
                if self.current == "start":
                    rows = [{"id": "collection", "role": "button"}]
                    return {"route": "/library", "accessibility": rows, "dom": rows}
                if self.remaining_shell_reads:
                    self.remaining_shell_reads -= 1
                    return {"route": "/collection", "accessibility": [], "dom": []}
                rows = [{"id": "CollectionContent", "role": "main"}]
                return {"route": "/collection", "accessibility": rows, "dom": rows}

        fixture = {"id": "collection-readiness", "reset": "http://localhost/",
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": "collection"}],
                   "routeReadyIds": {"/collection": ["CollectionContent"]}}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            result = crawl.run(Collection(), store, fixture, platform="browser", build="test", budget=1)
            graph = json.loads(Path(result["graph"]).read_text())
            action, = graph["screens"][graph["start"]]
            destination, = graph["screens"][graph["start"]][action]
            observation = graph["observations"][destination]
            saved = json.loads((store.directory / "observations" / f"{observation}.json").read_text())
            self.assertEqual(graph["identities"][destination]["route"], "/collection")
            self.assertEqual([row["id"] for row in saved["elements"]["dom"]], ["CollectionContent"])

    def test_given_duplicate_list_labels_when_replayed_then_each_row_uses_its_current_id(self):
        class SavedLists(Fixture):
            def open(self, url):
                self.epoch = getattr(self, "epoch", 1797186783400) + 1
                self.current = "lists"

            def observe_for_path(self):
                if self.current != "lists":
                    return {"route": "/" + self.current, "accessibility": [], "dom": []}
                rows = [{"id": f"AlgorithmsSavedList-list-{self.epoch}-{index}",
                         "name": "DFS fixture list", "role": "button"} for index in (1, 2)]
                if getattr(self, "collision", False):
                    rows.append({**rows[0], "id": f"AlgorithmsSavedList-list-{self.epoch + 1}-1"})
                return {"route": "/lists", "accessibility": rows, "dom": rows}

            def tap(self, strategy, selector):
                assert strategy == "id"
                target, = [row["id"] for row in self.observe_for_path()["dom"] if re.fullmatch(selector, row["id"])]
                self.actions.append(target)
                self.current = "selected-" + target.rsplit("-", 1)[1]

        fixture = {"id": "duplicate-lists", "reset": "http://localhost/", "discoverVisible": True,
                   "discoverBrowserIds": [r"AlgorithmsSavedList-list-\d{13}-\d+"]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = SavedLists()
            result = crawl.run(driver, store, fixture, platform="browser", build="original",
                               budget=2, traversal="dfs")
            path = Path(result["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            destinations = [target for outcomes in graph["screens"][start].values() for target in outcomes]
            self.assertEqual({graph["identities"][target]["route"] for target in destinations},
                             {"/selected-1", "/selected-2"})
            session = crawl.Crawl(driver, store, fixture, "browser", "original", path, None, None, None)
            for outcomes in graph["screens"][start].values():
                target, = outcomes
                session.reset()
                self.assertEqual(session.restore(outcomes[target]["route"], exact=True), target)
            self.assertEqual(len(set(driver.actions)), 4)

            driver.collision = True
            session.reset()
            _, available = session.read()
            row_one, = [key for key, action in graph["actions"].items() if action["selector"].endswith("-1")]
            self.assertNotIn(row_one, available)
            with self.assertRaisesRegex(DriverError, "missing or ambiguous"):
                session.apply(row_one)
            self.assertEqual(len(driver.actions), 4)

    def test_given_a_saved_symbol_bar_when_adding_a_shorter_swipe_then_only_that_checkpoint_offers_it(self):
        class SymbolBar(Fixture):
            def observe_for_path(self):
                return {"route": f"/{self.current}", "accessibility": [], "dom": [
                    {"id": "SymbolBarRow-g3", "locator": "app :: row"},
                    {"id": "ReorderableListHandle", "locator": "app :: row > handle", "gestureReachable": True},
                ]}

            def gesture(self, action, observation):
                self.actions.append(action)
                self.current = "reordered"

        base = {"id": "symbol-recovery", "reset": "http://localhost/", "discover": ["other"]}
        action = {"verb": "swipe", "strategy": "id", "selector": "ReorderableListHandle",
                  "within": "SymbolBarRow-g3", "to": [90, 51]}
        key = workflow.action_key(action)
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = SymbolBar()
            args = {"platform": "browser", "build": "original", "budget": 1, "traversal": "dfs"}
            first = crawl.run(driver, store, base, **args)
            path = Path(first["graph"])
            start = json.loads(path.read_text())["start"]
            crawl.run(driver, store, {**base, "checkpointSwipes": {start: [action]}}, **args)
            graph = json.loads(path.read_text())
            self.assertEqual(graph["start"], start)
            target, = graph["screens"][start][key]
            self.assertNotIn(key, graph["screens"][target])

            session = crawl.Crawl(driver, store, base, "browser", "original", path, None, None, None)
            session.reset()
            self.assertEqual(session.restore(graph["screens"][start][key][target]["route"], exact=True), target)
            self.assertEqual(driver.actions, [action, action])

    def test_given_a_saved_browser_screen_when_a_checkpoint_scroll_is_added_then_its_route_replays(self):
        class ScrollFixture(Fixture):
            def gesture(self, action, observation):
                self.actions.append(action)
                self.current = "a"

        base = {"id": "scroll-recovery", "reset": "http://localhost/", "discover": ["b"]}
        action = {"verb": "scroll", "from": [210, 680], "to": [210, 298]}
        key = workflow.action_key(action)
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = ScrollFixture()
            args = {"platform": "browser", "build": "original", "budget": 1, "traversal": "dfs"}
            first = crawl.run(driver, store, base, **args)
            path = Path(first["graph"])
            start = json.loads(path.read_text())["start"]
            checkpoint = {**base, "checkpointScrolls": {start: [action]}}
            crawl.run(driver, store, checkpoint, **args)
            graph = json.loads(path.read_text())
            self.assertEqual(graph["start"], start)
            target, = graph["screens"][start][key]
            self.assertNotIn(key, graph["screens"][target])
            route = graph["screens"][start][key][target]["route"]

            session = crawl.Crawl(driver, store, base, "browser", "original", path, None, None, None)
            session.reset()
            self.assertEqual(session.restore(route, exact=True), target)
            self.assertEqual(driver.actions[-2:], [action, action])

    def test_given_two_scrolls_reach_a_checkpoint_when_resuming_then_it_prefers_the_scoped_route(self):
        original = {"verb": "scroll", "from": [210, 680], "to": [210, 330]}
        calibrated = {**original, "to": [210, 325]}

        class Viewport(Fixture):
            screens = {"start": screen("Top"), "viewport": screen("Saved viewport", "finish"),
                       "drifted": screen("Changed viewport"), "finish": screen("Finished")}
            drift = False

            def gesture(self, action, observation):
                self.actions.append(action)
                self.current = "drifted" if action == original and self.drift else "viewport"

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["finish"], "actions": [original]}
        options = {"platform": "browser", "build": "original", "budget": 1, "traversal": "ranked"}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = Viewport()
            first = crawl.run(driver, store, fixture, **options)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            original_key = workflow.action_key(original)
            calibrated_key = workflow.action_key(calibrated)
            viewport, = graph["screens"][start][original_key]
            original_route = graph["screens"][start][original_key][viewport]["route"]
            crawl.run(driver, store, {**fixture, "checkpointScrolls": {start: [calibrated]}}, **options)
            self.assertEqual(driver.actions, [original, calibrated])

            driver.actions.clear()
            driver.drift = True
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                crawl.run(driver, store, fixture, **options)
            self.assertEqual(driver.actions, [calibrated, "finish"])
            graph = json.loads(path.read_text())
            outcome, = next(iter(graph["screens"][viewport].values())).values()
            self.assertEqual(outcome["route"][0], {"screen": start, "target": calibrated_key, "nextScreen": viewport})
            self.assertEqual(graph["screens"][start][original_key][viewport]["route"], original_route)

            driver.drift = False
            driver.actions.clear()
            replayed = crawl.run(driver, store, fixture, destination=viewport, replay_route=original_route, **options)
            self.assertEqual(replayed["replayedSteps"], 1)
            self.assertEqual(driver.actions, [original])

    def test_given_a_mascot_swipe_when_discovery_reaches_the_dock_then_it_records_the_resting_edge(self):
        class Mascot(Fixture):
            def open(self, url):
                self.edge = "right"
                self.in_flight = 0

            def gesture(self, action, observation):
                self.edge = "left"
                self.in_flight = 3

            def observe_for_path(self):
                pose = "landing" if self.in_flight else "leaning"
                self.in_flight = max(0, self.in_flight - 1)
                return {"route": "/settings", "accessibility": [
                    {"id": "AgentMascot", "role": "button", "name": "Open the agent"},
                ], "dom": [
                    {"id": "AgentMascot", "gestureReachable": True},
                    {"id": f"AgentMascot-edge-{self.edge}"},
                    {"id": f"AgentMascot-pose-{pose}"},
                ]}

        fixture = {"id": "dock", "reset": "http://localhost/", "actions": [
            {"verb": "swipe", "strategy": "id", "selector": "AgentMascot", "to": [13, 48]},
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = Mascot()
            args = {"platform": "browser", "build": "original", "budget": 1, "traversal": "dfs"}
            result = crawl.run(driver, store, fixture, **args)
            path = Path(result["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            action, = graph["screens"][start]
            resting, = graph["screens"][start][action]
            evidence = store.directory / "observations" / f'{graph["observations"][resting]}.json'
            ids = {node["id"] for node in json.loads(evidence.read_text())["elements"]["dom"]}
            self.assertEqual(ids, {"AgentMascot", "AgentMascot-edge-left", "AgentMascot-pose-leaning"})

            session = crawl.Crawl(driver, store, fixture, "browser", "original", path, None, None, None)
            session.reset()
            settled_route = [{"screen": start, "target": action, "nextScreen": resting}]
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                self.assertEqual(session.restore(settled_route, exact=True), resting)

            session.reset()
            session.read()
            session.apply(action)
            landing, _ = session.read()
            self.assertNotEqual(landing, resting)
            session.reset()
            historical = [{"screen": start, "target": action, "nextScreen": landing}]
            self.assertEqual(session.restore(historical, exact=True), landing)

    def test_given_repeated_viewport_drift_when_restoring_siblings_then_dfs_visits_other_branches(self):
        class Viewports(Fixture):
            screens = {"start": screen("Top", "independent"),
                       "old": screen("Original", "one", "two", "three", "four"),
                       "new": screen("Other viewport"), "independent": screen("Independent"),
                       **{name: screen(name) for name in ("one", "two", "three", "four")}}
            viewport = "old"

            def gesture(self, action, observation):
                self.actions.append((self.current, "scroll"))
                if self.current == "start":
                    self.current = self.viewport

        fixture = {"id": "test", "reset": "http://localhost/",
                   "discover": ["one", "two", "three", "four", "independent"],
                   "preferActionPrefixes": ["one", "two", "three", "four", "scroll", "independent"],
                   "actions": [{"verb": "scroll", "from": [210, 680], "to": [210, 260]}]}
        args = {"platform": "browser", "build": "original", "traversal": "dfs"}
        rig = Viewports()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            first = crawl.run(rig, store, fixture, budget=1, **args)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            scroll, = [key for key, action in graph["actions"].items() if action["verb"] == "scroll"]
            old, = graph["screens"][start][scroll]
            rig.viewport = "new"
            rig.actions.clear()

            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                continued = crawl.run(rig, store, fixture, budget=5, **args)
                self.assertIn("independent", rig.actions)
                self.assertEqual(len(continued["restoreFailures"]), 2)
                self.assertEqual(continued["deferredRestoreOutcomes"], 1)
                graph = json.loads(path.read_text())
                self.assertIn(old, graph["screens"][start][scroll])
                self.assertTrue(all(not outcomes for outcomes in graph["screens"][old].values()))

                rig.viewport = "old"
                rig.actions.clear()
                crawl.run(rig, store, fixture, budget=1, **args)
                self.assertIn("one", rig.actions)

    def test_given_a_batch_stalls_on_a_viewport_when_dfs_resumes_then_it_tries_the_available_sibling(self):
        class Viewports(Fixture):
            screens = {"start": screen("Top", "independent"), "old": screen("Original", "one", "two"),
                       "new": screen("Other viewport"), "independent": screen("Independent"),
                       "one": screen("One"), "two": screen("Two")}
            viewport = "old"

            def gesture(self, action, observation):
                self.actions.append((self.current, "scroll"))
                if self.current == "start":
                    self.current = self.viewport

        fixture = {"id": "test", "reset": "http://localhost/",
                   "discover": ["one", "two", "independent"], "preferActionPrefixes": ["scroll", "independent"],
                   "actions": [{"verb": "scroll", "from": [210, 680], "to": [210, 260]}]}
        args = {"platform": "browser", "build": "original", "traversal": "dfs"}
        rig = Viewports()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            first = crawl.run(rig, store, fixture, budget=2, **args)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            scroll, = [key for key, action in graph["actions"].items() if action["verb"] == "scroll"]
            old, = graph["screens"][start][scroll]
            rig.viewport = "new"

            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                crawl.run(rig, store, fixture, budget=2, **args)
                stalled = crawl.run(rig, store, fixture, budget=2, **args)
                self.assertEqual(stalled["viewportContinuation"], 1)
                stopped = crawl.run(rig, store, fixture, budget=1, stop_requested=lambda: True, **args)
                self.assertTrue(stopped["checkpointed"])
                self.assertEqual(stopped["viewportContinuation"], 1)

                rig.actions.clear()
                resumed = crawl.run(rig, store, fixture, budget=1, **args)
                self.assertNotIn("restoreFailures", resumed)
                self.assertIn("independent", rig.actions)
                graph = json.loads(path.read_text())
                self.assertIn(old, graph["screens"][start][scroll])
                self.assertTrue(all(not outcomes for key, outcomes in graph["screens"][old].items() if key != scroll))

                rig.viewport = "old"
                replayed = crawl.run(rig, store, fixture, budget=1, destination=old, **args)
                self.assertEqual(replayed["replayedSteps"], 1)
                rig.actions.clear()
                crawl.run(rig, store, fixture, budget=1, **args)
                self.assertIn("one", rig.actions)

    def test_given_a_batch_makes_partial_progress_when_dfs_resumes_then_it_finishes_available_siblings(self):
        class Viewports(Fixture):
            screens = {"start": screen("Top", "first", "second"),
                       "old": screen("Original", "one", "two"),
                       "new": screen("Other viewport"), "one": screen("One"), "two": screen("Two"),
                       "first": screen("First"), "second": screen("Second")}
            viewport = "old"

            def gesture(self, action, observation):
                if self.current == "start":
                    self.current = self.viewport

        fixture = {"id": "test", "reset": "http://localhost/",
                   "discover": ["one", "two", "first", "second"],
                   "preferActionPrefixes": ["scroll", "first", "second"],
                   "actions": [{"verb": "scroll", "from": [210, 680], "to": [210, 260]}]}
        args = {"platform": "browser", "build": "original", "traversal": "dfs"}
        rig = Viewports()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            crawl.run(rig, store, fixture, budget=2, **args)
            rig.viewport = "new"
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                crawl.run(rig, store, fixture, budget=2, **args)
                partial_batch = crawl.run(rig, store, fixture, budget=3, **args)
                self.assertEqual(len(partial_batch["restoreFailures"]), 2)
                self.assertIn("first", rig.actions)
                self.assertNotIn("second", rig.actions)

                resumed = crawl.run(rig, store, fixture, budget=2, **args)
                self.assertIn("second", rig.actions)
                self.assertNotIn("restoreFailures", resumed)

                rig.viewport = "old"
                crawl.run(rig, store, fixture, budget=1, **args)
                self.assertIn("one", rig.actions)

    def test_given_a_named_swipe_reaches_two_viewports_when_dfs_restores_then_both_paths_are_retained(self):
        class Toolbar(Fixture):
            screens = {name: {**screen(name, "toolbar", *buttons), "route": route}
                       for name, buttons, route in (
                           ("start", (), "/editor"), ("old", ("old-next",), "/editor"),
                           ("new", ("new-next",), "/editor"), ("new-next", (), "/detail"),
                           ("departed", (), "/elsewhere"))}
            viewport = "old"

            def gesture(self, action, observation):
                self.actions.append("swipe")
                self.current = self.viewport

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["old-next", "new-next"],
                   "preferActionPrefixes": ["old-next", "new-next"],
                   "actions": [{"verb": "swipe", "strategy": "id", "selector": "toolbar", "to": [5, 59]}]}
        rig = Toolbar()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "traversal": "dfs"}
            first = crawl.run(rig, store, fixture, budget=1, **args)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            swipe, = graph["screens"][start]
            old, = graph["screens"][start][swipe]
            rig.viewport = "new"
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                continued = crawl.run(rig, store, fixture, budget=2, **args)
                self.assertEqual(continued["restoredSwipeOutcomes"], 1)
                graph = json.loads(path.read_text())
                new, = set(graph["screens"][start][swipe]) - {old}
                self.assertEqual(graph["screens"][start][swipe][new]["route"],
                                 [{"screen": start, "target": swipe, "nextScreen": new}])
                self.assertIn("new-next", rig.actions)
                with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                    crawl.run(rig, store, fixture, budget=1, destination=old, **args)
                self.assertEqual(set(json.loads(path.read_text())["screens"][start][swipe]), {old, new})
                rig.viewport = "departed"
                with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                    crawl.run(rig, store, fixture, budget=1, destination=old, **args)
                graph = json.loads(path.read_text())
                self.assertEqual(set(graph["screens"][start][swipe]), {new})
                self.assertIn(swipe, graph["replayPending"][start])

    def test_given_a_scroll_reaches_two_viewports_when_dfs_restores_then_both_paths_are_retained(self):
        class Viewports(Fixture):
            screens = {"start": screen("Top"), "old": screen("Old viewport", "old-next"),
                       "new": screen("New viewport", "new-next"), "new-next": screen("New detail")}
            viewport = "old"

            def gesture(self, action, observation):
                self.actions.append("scroll")
                self.current = self.viewport

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["old-next", "new-next"],
                   "preferActionPrefixes": ["old-next", "new-next"],
                   "actions": [{"verb": "scroll", "from": [210, 680], "to": [210, 260]}]}
        rig = Viewports()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "traversal": "dfs"}
            first = crawl.run(rig, store, fixture, budget=1, **args)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            scroll, = graph["screens"][start]
            old, = graph["screens"][start][scroll]
            rig.viewport = "new"
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                continued = crawl.run(rig, store, fixture, budget=2, **args)
                self.assertEqual(continued["restoredScrollOutcomes"], 1)
                graph = json.loads(path.read_text())
                self.assertIn(old, graph["screens"][start][scroll])
                new, = set(graph["screens"][start][scroll]) - {old}
                self.assertEqual(graph["screens"][start][scroll][new]["route"],
                                 [{"screen": start, "target": scroll, "nextScreen": new}])
                self.assertIn("new-next", rig.actions)
                with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                    crawl.run(rig, store, fixture, budget=1, destination=old, **args)
            self.assertEqual(set(json.loads(path.read_text())["screens"][start][scroll]), {old, new})

    def test_given_a_nearby_scroll_viewport_when_dfs_restores_then_it_preserves_the_original_later_edge(self):
        class Viewports(Fixture):
            screens = {"start": screen("Top"), "first": screen("First"),
                       "second": screen("Second", "finish"), "near": screen("Nearby", "near-next"),
                       "different": screen("Different"), "near-next": screen("Nearby detail")}
            shifted = False

            def gesture(self, action, observation):
                next_screen = {"start": "near" if self.shifted else "first", "first": "second", "near": "different"}
                self.actions.append(self.current)
                self.current = next_screen.get(self.current, self.current)

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["finish", "near-next"],
                   "preferActionPrefixes": ["finish", "near-next"],
                   "actions": [{"verb": "scroll", "from": [210, 680], "to": [210, 260]}]}
        rig = Viewports()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "traversal": "dfs"}
            first = crawl.run(rig, store, fixture, budget=2, **args)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            scroll, = graph["screens"][start]
            original, = graph["screens"][start][scroll]
            second, = graph["screens"][original][scroll]
            rig.shifted = True
            rig.actions.clear()

            def equivalent(crawler, step, observed):
                return step["nextScreen"] == original and crawler.driver.current == "near"

            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                with patch.object(crawl.Crawl, "same_browser_checkpoint", equivalent):
                    continued = crawl.run(rig, store, fixture, budget=2, **args)
            graph = json.loads(path.read_text())
            self.assertIn(second, graph["screens"][original][scroll])
            self.assertEqual(continued["restoredScrollOutcomes"], 1)
            nearby, = set(graph["screens"][start][scroll]) - {original}
            self.assertEqual(graph["screens"][start][scroll][nearby]["route"],
                             [{"screen": start, "target": scroll, "nextScreen": nearby}])
            self.assertEqual(rig.actions, ["start", "near-next"])
            next_action = next(key for key, action in graph["actions"].items() if action.get("selector") == "near-next")
            detail, = graph["screens"][nearby][next_action]

            rig.actions.clear()
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                later = crawl.run(rig, store, fixture, budget=2, **args)
            graph = json.loads(path.read_text())
            self.assertIn(second, graph["screens"][original][scroll])
            self.assertNotIn("restoredScrollOutcomes", later)
            self.assertIn(detail, graph["screens"][detail][scroll])
            self.assertEqual(rig.actions, ["start", "near-next", "near-next"])

    def test_given_a_scroll_transport_timeout_when_dfs_resumes_then_it_retries_from_a_clean_fixture_once(self):
        class ScrollFixture(Fixture):
            screens = {"start": screen("Top"), "bottom": screen("Bottom")}

            def gesture(self, action, observation):
                self.actions.append(self.current)
                self.current = "bottom"
                HarnessDriver("wf", "browser", "fixture").gesture(action, observation)

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "scroll", "from": [210, 680], "to": [210, 260]},
        ]}
        stopped = subprocess.TimeoutExpired("wf browser swipe", 60)
        succeeded = subprocess.CompletedProcess("wf browser swipe", 0, '{"ok":true}', "")
        for retry, expected in ((succeeded, (1, 0)), (stopped, (0, 1))):
            with self.subTest(expected=expected), tempfile.TemporaryDirectory() as root:
                # The first command times out after the screen has already moved.
                driver = ScrollFixture()
                store = PathStore(Path(root))
                with patch("ui.infrastructure.driver.subprocess.run", side_effect=[stopped, retry]) as transport:
                    first = crawl.run(driver, store, fixture, platform="browser", build="original",
                                      budget=1, traversal="dfs")
                    self.assertTrue(first.get("checkpointed"))
                    self.assertEqual(first["scrollRetry"]["error"], "swipe: harness command exceeded 60 seconds")
                    self.assertEqual(first["coverage"]["pending"], 1)
                    self.assertEqual(first["coverage"]["blocked"], 0)
                    self.assertEqual(driver.current, "bottom")

                    second = crawl.run(driver, store, fixture, platform="browser", build="original",
                                       budget=1, traversal="dfs")
                    self.assertEqual((second["coverage"]["attempted"], second["coverage"]["blocked"]), expected)
                    self.assertEqual(driver.actions, ["start", "start"])
                    self.assertEqual(transport.call_count, 2)

    def test_given_a_stop_request_during_restore_when_dfs_resumes_then_it_keeps_the_pending_action(self):
        class Chain(Fixture):
            screens = {"start": screen("Start", "a"), "a": screen("A", "deep"),
                       "deep": screen("Deep", "finish"), "finish": screen("Finish")}

        stopping = Event()

        class StopDuringRestore(Chain):
            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                stopping.set()

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["a", "deep", "finish"]}
        args = {"platform": "browser", "build": "original", "traversal": "dfs"}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            first = crawl.run(Chain(), store, fixture, budget=2, **args)
            driver = StopDuringRestore()
            stopped = crawl.run(driver, store, fixture, budget=1, stop_requested=stopping.is_set, **args)
            self.assertTrue(stopped["checkpointed"])
            self.assertEqual(driver.actions, ["a"])
            self.assertNotIn("restoreFailures", stopped)
            self.assertEqual(stopped["coverage"], first["coverage"])

            resumed_driver = Chain()
            resumed = crawl.run(resumed_driver, store, fixture, budget=1, **args)
            self.assertEqual(resumed_driver.actions, ["a", "deep", "finish"])
            self.assertEqual(resumed["coverage"]["pending"], 0)

    def test_given_a_stop_request_during_a_tap_when_dfs_resumes_then_it_continues_from_saved_coverage(self):
        stopping = Event()

        class StopDuringTap(Fixture):
            def tap(self, strategy, selector):
                super().tap(strategy, selector)
                stopping.set()

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["a", "b", "deep"]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            first_driver = StopDuringTap()
            first = crawl.run(first_driver, store, fixture, platform="browser", build="original",
                              budget=4, traversal="dfs", stop_requested=stopping.is_set)
            self.assertEqual(first_driver.actions, ["a"])
            self.assertTrue(first["checkpointed"])
            self.assertEqual(first["coverage"], {"states": 2, "attempted": 1, "blocked": 0, "pending": 2})

            resumed_driver = Fixture()
            resumed = crawl.run(resumed_driver, store, fixture, platform="browser", build="original",
                                budget=4, traversal="dfs")
            self.assertEqual(resumed["graph"], first["graph"])
            self.assertEqual(resumed_driver.actions, ["a", "deep", "b"])
            self.assertEqual(resumed["coverage"], {"states": 4, "attempted": 3, "blocked": 0, "pending": 0})

    def test_given_a_browser_when_observing_a_path_then_one_call_preserves_both_hierarchies(self):
        driver = HarnessDriver("wf", "browser", "fixture")
        dom = [{"id": "fuzzer-fixture-route", "label": "/editor"}]
        accessibility = [{"role": "button", "name": "Submit"}]
        with patch.object(driver, "_run", return_value={"dom": dom, "accessibility": accessibility, "elements": dom}) as run:
            observation = driver.observe_for_path()
        run.assert_called_once_with("hierarchy", "--paired")
        self.assertEqual(observation, {"dom": dom, "accessibility": accessibility, "route": "/editor"})

    def test_given_recording_badges_when_observing_a_path_then_only_app_elements_are_returned(self):
        driver = HarnessDriver("wf", "browser", "fixture")
        base = ":root > body:nth-child(2)"
        controls = {"id": "counter", "text": "3", "locator": f"{base} > output:nth-child(1)"}
        dom = [
            controls,
            {"id": "wf-browser-tap-indicator", "text": "1", "locator": f"{base} > div:nth-child(2)"},
            {"id": "wf-browser-drag-indicator", "locator": f"{base} > svg:nth-child(3)"},
            {"id": "wf-browser-drag-indicator-end", "locator": f"{base} > svg:nth-child(3) > circle:nth-child(1)"},
            {"id": None, "text": "3", "locator": f"{base} > svg:nth-child(3) > text:nth-child(2)"},
            {"id": "wf-browser-stroke-indicator", "locator": f"{base} > svg:nth-child(4)"},
            {"id": None, "text": "4", "locator": f"{base} > svg:nth-child(4) > text:nth-child(2)"},
        ]
        with patch.object(driver, "_run", return_value={"dom": dom, "accessibility": []}):
            self.assertEqual(driver.observe_for_path()["dom"], [controls])

    def test_given_an_older_browser_cli_when_observing_then_separate_reads_remain_supported(self):
        driver = HarnessDriver("wf", "browser", "fixture")
        dom = [{"id": "fuzzer-fixture-route", "label": "/editor"}]
        accessibility = [{"role": "button", "name": "Submit"}]
        unsupported = DriverError("hierarchy", "unexpected argument '--paired' found")
        with patch.object(driver, "_run", side_effect=[unsupported, {"elements": dom}, {"elements": accessibility},
                                                      {"elements": dom}, {"elements": accessibility}]) as run:
            first = driver.observe_for_path()
            second = driver.observe_for_path()
        self.assertEqual(first, {"dom": dom, "accessibility": accessibility, "route": "/editor"})
        self.assertEqual(first, second)
        self.assertEqual([entry.args for entry in run.call_args_list], [
            ("hierarchy", "--paired"), ("hierarchy", "--markup"), ("hierarchy", "--interactive"),
            ("hierarchy", "--markup"), ("hierarchy", "--interactive"),
        ])

    def test_given_an_empty_pad_with_a_hidden_template_when_dfs_runs_then_drawing_waits_for_the_template(self):
        class Pad(Fixture):
            def open(self, url):
                self.template = "Show template"
                self.hint = "Empty pad"
                self.actions = []

            def observe_for_path(self):
                return {"dom": [{"id": "pad"}, {"text": self.hint}, {"id": "show", "text": self.template}],
                        "accessibility": []}

            def tap(self, strategy, selector):
                self.actions.append("show")
                self.template = "Hide template"

            def gesture(self, action, observation):
                self.actions.append("draw")
                self.hint = "Ink present"

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": "show"},
            {"verb": "draw-strokes-on", "strategy": "id", "selector": "pad", "source": "template",
             "whenText": ["Empty pad", "Hide template"]},
        ]}
        with tempfile.TemporaryDirectory() as root:
            driver = Pad()
            crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="original",
                      budget=2, traversal="dfs")
            self.assertEqual(driver.actions, ["show", "draw"])

    def test_given_a_fixture_search_when_a_query_is_typed_then_dfs_does_not_append_it_again(self):
        class Search(Fixture):
            def open(self, url):
                self.query = ""
                self.lookups = 0

            def observe_for_path(self):
                search = {"id": "search"}
                if self.snapshot_field:
                    search["inputEmpty"] = not self.query
                return {"dom": [search, {"text": "No results" if self.query else "All results"}],
                        "accessibility": []}

            def element(self, strategy, selector):
                self.lookups += 1
                return {"text": self.query}

            def tap(self, strategy, selector):
                pass

            def enter_text(self, text):
                self.query += text

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [{
            "verb": "input-text", "strategy": "id", "selector": "search", "text": "miss", "whenEmpty": True,
        }]}
        starts = []
        for snapshot_field in (False, True):
            with self.subTest(snapshot_field=snapshot_field), tempfile.TemporaryDirectory() as root:
                driver = Search()
                driver.snapshot_field = snapshot_field
                result = crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="original",
                                   budget=4, traversal="dfs")
                self.assertEqual(driver.query, "miss")
                self.assertEqual(result["coverage"]["pending"], 0)
                starts.append(json.loads(Path(result["graph"]).read_text())["start"])
                self.assertEqual(driver.lookups == 0, snapshot_field)
        self.assertEqual(starts[0], starts[1])

    def test_given_a_declared_browser_row_when_it_has_no_accessibility_role_then_dfs_still_taps_it(self):
        class BrowserRows(Fixture):
            screens = {"start": {"dom": [{"id": "SettingsRow-Appearance"},
                                         {"id": "SettingsRow-AppearanceLabel"}], "accessibility": []},
                       "SettingsRow-Appearance": {"dom": [{"text": "Appearance"}], "accessibility": []}}

        fixture = {"id": "test", "reset": "http://localhost/", "discoverVisible": True,
                   "discoverBrowserIds": ["^SettingsRow-Appearance$"]}
        with tempfile.TemporaryDirectory() as root:
            driver = BrowserRows()
            result = crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="original",
                               budget=2, traversal="dfs")
            self.assertEqual(driver.actions, ["SettingsRow-Appearance"])
            self.assertEqual(result["coverage"]["pending"], 0)

    def test_given_sidebar_feature_controls_when_dfs_runs_then_the_feature_branch_precedes_shell_actions(self):
        class SidebarApp(Fixture):
            screens = {"start": screen("Start", "a", "feature"), "feature": screen("Feature", "detail"),
                       "detail": screen("Detail"), "a": screen("Shell")}

        fixture = {"id": "test", "reset": "http://localhost/", "preferActionPrefixes": ["feature"],
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": key}
                               for key in ("a", "feature", "detail")]}
        with tempfile.TemporaryDirectory() as root:
            driver = SidebarApp()
            result = crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="original",
                               budget=3, traversal="dfs")
            self.assertEqual(driver.actions, ["feature", "detail", "a"])
            self.assertEqual(result["coverage"]["pending"], 0)

    def test_given_a_verified_route_from_the_live_screen_when_dfs_backtracks_then_it_avoids_reset(self):
        class BacktrackingApp(Fixture):
            screens = {"start": screen("Start", "a"), "a": screen("A", "back", "finish"),
                       "finish": screen("Finished")}

            def __init__(self, fail_on_return):
                super().__init__()
                self.opens = 0
                self.fail_on_return = fail_on_return
                self.returned = False

            def open(self, url):
                super().open(url)
                self.opens += 1
                self.returned = False

            def tap(self, strategy, selector):
                if self.fail_on_return and self.returned and selector == "^a$":
                    raise DriverError("tap-on", "The live route requires a clean fixture")
                super().tap(strategy, selector)
                if self.current == "back":
                    self.current = "start"
                    self.returned = True

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "back", "finish")
        ]}
        for fail_on_return, opens in ((False, 1), (True, 2)):
            with self.subTest(fail_on_return=fail_on_return), tempfile.TemporaryDirectory() as root:
                driver = BacktrackingApp(fail_on_return)
                result = crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="original",
                                   budget=3, traversal="dfs")
                self.assertEqual(driver.actions, ["a", "back", "a", "finish"])
                self.assertEqual(driver.opens, opens)
                self.assertEqual(result["coverage"]["attempted"], 3)
                adjustments = result.get("checkpointAdjustments", [])
                self.assertEqual([entry["reason"] for entry in adjustments], ["live-route-reset"] if fail_on_return else [])

    def test_given_an_empty_practice_pad_when_dfs_draws_then_its_strokes_are_replayable(self):
        class PracticePad(HarnessDriver):
            def __init__(self):
                super().__init__("wf", "browser", "fixture")
                self.draws = 0

            def open(self, url):
                self.hint = "Write it as large as you like."

            def observe_for_path(self):
                return {"dom": [{"id": "practice-pad"}, {"text": self.hint}], "accessibility": []}

            def _run(self, verb, *arguments):
                assert (verb, *arguments) == ("draw-strokes-on", "--id", "^practice-pad$", "--source", "template",
                                             "--human=false")
                self.draws += 1
                self.hint = "3 strokes"

        fixture = {"id": "practice", "reset": "http://localhost/", "actions": [{
            "verb": "draw-strokes-on", "strategy": "id", "selector": "practice-pad", "source": "template",
            "whenText": "Write it as large as you like.",
        }]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "budget": 3, "traversal": "dfs"}
            driver = PracticePad()
            report = crawl.run(driver, store, fixture, **args)
            self.assertEqual(driver.draws, 1)
            self.assertEqual(report["coverage"]["pending"], 0)
            graph = json.loads(Path(report["graph"]).read_text())
            _, outcomes = next(iter(graph["screens"][graph["start"]].items()))
            destination, = outcomes
            result = crawl.run(driver, store, fixture, destination=destination, **args)
            self.assertEqual(result["replayedSteps"], 1)
            self.assertEqual(driver.draws, 2)

    def test_given_a_saved_route_marker_when_the_driver_now_reports_the_route_then_replay_matches(self):
        class BrowserFixture(Fixture):
            reports_route = False
            prefix = "/fixture"

            def observe_for_path(self):
                route = f"{self.prefix}/{self.current}"
                marker = {"id": "fuzzer-fixture-route", "label": route}
                view = {"dom": [*self.screens[self.current]["elements"], marker], "accessibility": []}
                return {**view, "route": route} if self.reports_route else view

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": "a"}
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "budget": 1}
            result = crawl.run(BrowserFixture(), store, fixture, **args)
            graph = json.loads(Path(result["graph"]).read_text())
            _, outcomes = next(iter(graph["screens"][graph["start"]].items()))
            destination, = outcomes

            driver = BrowserFixture()
            driver.reports_route = True
            replay = crawl.run(driver, store, fixture, destination=destination, **args)
            self.assertEqual(replay["replayedSteps"], 1)

            driver.prefix = "/different"
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                    crawl.run(driver, store, fixture, destination=destination, **args)

    def test_given_a_clipped_list_row_when_replaying_a_scroll_then_only_its_redundant_dom_row_can_differ(self):
        boundary = {"id": "row", "label": "Onboarding", "text": ""}
        next_row = {"id": "row", "label": "Pairing", "text": ""}
        heading = {"id": None, "label": None, "text": "DS golden tests"}
        accessibility = [
            {"id": "row", "role": "button", "name": label} for label in ("Onboarding", "Pairing")
        ]
        original = {"dom": [heading, boundary, next_row], "accessibility": accessibility}
        clipped = {"dom": [heading, next_row], "accessibility": accessibility}
        self.assertEqual(identity.browser_view_match(original, original, after_scroll=False), "same-hierarchy")
        self.assertEqual(identity.browser_view_match(original, clipped, after_scroll=True), "scroll-edge-row")
        clipped_text = {**original, "dom": [heading, boundary, next_row, {"id": None, "label": None, "text": "Pairing"}]}
        self.assertEqual(identity.browser_view_match(original, clipped_text, after_scroll=True), "scroll-edge-row")
        self.assertIsNone(identity.browser_view_match(original, clipped, after_scroll=False))
        changed = {**clipped, "accessibility": [accessibility[0], {**accessibility[1], "enabled": False}]}
        self.assertIsNone(identity.browser_view_match(original, changed, after_scroll=True))
        self.assertIsNone(identity.browser_view_match(original, {**clipped, "dom": [next_row]}, after_scroll=True))

    def test_given_a_compatible_checkpoint_when_the_next_control_is_missing_then_replay_stops(self):
        step = {"screen": "root", "target": "scroll", "nextScreen": "expected"}
        calls = []

        def read():
            return ("nearby", {}) if calls else ("root", {"scroll": "scroll"})

        with self.assertRaises(checkpoints.CheckpointDrift):
            checkpoints.restore_route([step], read, calls.append, lambda: None, wait_seconds=0,
                                      equivalent=lambda *_: True, required_action="favorite")
        self.assertEqual(calls, ["scroll"])

    def test_given_a_known_alternate_viewport_when_discovering_then_two_observations_end_the_restore(self):
        step = {"screen": "root", "target": "scroll", "nextScreen": "expected"}

        def known(previous, screen):
            return previous == step and screen == "known"

        def restore(sequence, **options):
            observations = iter([("root", {"scroll": "scroll"})] + [(screen, {}) for screen in sequence])
            return checkpoints.restore_route([step], lambda: next(observations), lambda _: None, lambda: None,
                                             **options)

        with patch.object(checkpoints.time, "sleep"):
            with self.assertRaises(checkpoints.CheckpointDrift) as failure:
                restore(["known", "known", "expected"], settled_alternate=known)
            self.assertEqual(failure.exception.observed_route, [{**step, "nextScreen": "known"}])
            self.assertEqual(restore(["known", "expected"], settled_alternate=known), "expected")
            self.assertEqual(restore(["known", "unknown", "known", "expected"], settled_alternate=known), "expected")
            self.assertEqual(restore(["unknown", "unknown", "expected"], settled_alternate=known), "expected")
            self.assertEqual(restore(["known", "known", "expected"]), "expected")

    def test_given_an_adjusted_prefix_when_later_scroll_drifts_then_it_is_not_an_exact_observed_route(self):
        steps = [{"screen": "root", "target": "open", "nextScreen": "first"},
                 {"screen": "first", "target": "scroll", "nextScreen": "second"}]
        observations = iter([("root", {"open": "open"}), ("near-first", {"scroll": "scroll"}),
                             ("near-second", {})])
        tapped = []
        with self.assertRaises(checkpoints.CheckpointDrift) as failure:
            checkpoints.restore_route(steps, lambda: next(observations), tapped.append, lambda: None,
                                      wait_seconds=0, equivalent=lambda step, _: step == steps[0])
        self.assertEqual(tapped, ["open", "scroll"])
        self.assertIsNone(failure.exception.observed_route)

    def test_given_a_legacy_checkpoint_failure_when_resuming_then_the_undispatched_action_is_retried(self):
        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b")
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "budget": 1, "traversal": "dfs"}
            initial = crawl.run(Fixture(), store, fixture, **args)
            path = Path(initial["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            pending = next(action for action in graph["screens"][start] if action.startswith("b:"))
            error = "Checkpoint expected screen old, observed new"
            graph["blocked"][start] = {pending: error}
            path.write_text(json.dumps(graph))

            resumed = Fixture()
            result = crawl.run(resumed, store, fixture, **args)
            self.assertEqual(resumed.actions, ["b"])
            self.assertEqual(result["coverage"]["blocked"], 0)
            self.assertEqual(json.loads(path.read_text())["historicalRestoreFailures"][start][pending], error)

    def test_given_legacy_screen_images_when_imported_then_steps_reference_the_existing_images(self):
        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": "a"}
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            result = crawl.run(Fixture(), store, fixture, platform="browser", build="original", budget=1)
            graph_path = Path(result["graph"])
            graph = json.loads(graph_path.read_text())
            directory = Path(root) / "crawl-screenshots" / graph_path.stem
            directory.mkdir(parents=True)
            for fingerprint in graph["screens"]:
                (directory / f"{fingerprint}.png").write_bytes(fingerprint.encode())
            document = crawl_document.document(graph, store.directory)
            snapshots = {snapshot["fingerprint"]: snapshot for snapshot in document["snapshots"]}
            transition, = document["transitions"]
            for field, role in (("beforeScreenshot", "source"), ("afterScreenshot", "destination")):
                fingerprint = transition["step"][role]
                self.assertEqual(transition[field], snapshots[fingerprint]["screenshot"])
                self.assertEqual(snapshots[fingerprint]["screenshotSha256"], sha256(fingerprint.encode()).hexdigest())

    def test_given_replay_drift_when_resumed_then_only_the_changed_action_is_reverified(self):
        class ChangingFixture(Fixture):
            def element(self, strategy, selector):
                return {} if any(row.get("text") == selector for row in self.screens[self.current]["elements"]) else None

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b")
        ]}
        rig = ChangingFixture()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            plan = Path(root) / "completion.json"
            plan.write_text(json.dumps({"conditions": {"any": [
                {"visible": {"text": "A"}}, {"visible": {"text": "Updated A"}}
            ]}}))
            args = {"platform": "browser", "build": "original", "budget": 3, "traversal": "dfs"}
            initial = crawl.run(rig, store, fixture, journey=("open-a", plan), **args)
            crawl.run(rig, store, fixture, **args)
            journey = initial["journey"]
            path = Path(initial["graph"])
            rig.screens = {**rig.screens, "a": screen("Updated A")}
            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                    crawl.run(rig, store, fixture, destination=journey["screen"], journey=("open-a", plan), **args)
            graph = json.loads(path.read_text())
            drift, = graph["replayDrift"]
            self.assertEqual(drift["step"], journey["route"][0])
            self.assertEqual(list(drift["priorOutcomes"]), [journey["screen"]])
            self.assertEqual(list(drift["journeys"].values()), [journey])
            self.assertFalse(graph["journeys"])
            stored = crawl_document.document(graph, store.directory)
            self.assertTrue(any(row["name"] == "open-a" for row in stored["paths"]))

            rig.actions.clear()
            resumed = crawl.run(rig, store, fixture, journey=("open-a", plan), **args)
            self.assertEqual(rig.actions, ["a"])
            self.assertTrue(resumed["journey"]["met"])
            self.assertNotEqual(resumed["journey"]["screen"], journey["screen"])

    def test_given_two_verified_destinations_when_one_drifts_then_the_sibling_remains_replayable(self):
        class DestinationFixture(Fixture):
            def __init__(self, label):
                super().__init__()
                self.screens = {**self.screens, "a": screen(label)}

            def element(self, strategy, selector):
                return {} if any(row.get("text") == selector for row in self.screens[self.current]["elements"]) else None

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": "a"}
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            sibling_store = PathStore(Path(root) / "sibling")
            plan = Path(root) / "completion.json"
            plan.write_text(json.dumps({"conditions": {"any": [
                {"visible": {"text": label}} for label in ("First", "Sibling", "Updated")
            ]}}))
            args = {"platform": "browser", "build": "original", "budget": 1, "traversal": "ranked"}
            first = crawl.run(DestinationFixture("First"), store, fixture, journey=("first", plan), **args)
            sibling = crawl.run(DestinationFixture("Sibling"), sibling_store, fixture, journey=("sibling", plan), **args)
            path = Path(first["graph"])
            graph = json.loads(path.read_text())
            alternate = json.loads(Path(sibling["graph"]).read_text())
            root_state = graph["start"]
            first_screen, sibling_screen = (result["journey"]["screen"] for result in (first, sibling))
            action = first["journey"]["route"][0]["target"]
            for field in ("observations", "identities", "screenEvidence", "journeys"):
                graph[field].update(alternate[field])
            graph["screens"][sibling_screen] = alternate["screens"][sibling_screen]
            graph["screens"][root_state][action].update(alternate["screens"][root_state][action])
            path.write_text(json.dumps(graph))

            with patch.object(checkpoints, "restore_route", partial(checkpoints.restore_route, wait_seconds=0)):
                with self.assertRaisesRegex(DriverError, "Checkpoint expected screen"):
                    crawl.run(DestinationFixture("Updated"), store, fixture, destination=first_screen, **args)

            graph = json.loads(path.read_text())
            self.assertEqual(list(graph["screens"][root_state][action]), [sibling_screen])
            self.assertEqual({result["name"] for result in graph["journeys"].values()}, {"sibling"})
            drift, = graph["replayDrift"]
            self.assertEqual(list(drift["priorOutcomes"]), [first_screen])
            self.assertEqual({item["destination"] for item in drift["paths"]}, {first_screen})
            saved = crawl.run(DestinationFixture("Sibling"), store, fixture, destination=sibling_screen, **args)
            self.assertEqual(saved["replayedSteps"], 1)

            updated = DestinationFixture("Updated")
            crawl.run(updated, store, fixture, **args)
            self.assertEqual(updated.actions, ["a"])
            graph = json.loads(path.read_text())
            destinations = graph["screens"][root_state][action]
            self.assertIn(sibling_screen, destinations)
            self.assertEqual(len(destinations), 2)
            self.assertNotIn(action, graph["replayPending"][root_state])

    def test_given_repeated_restore_drift_when_crawling_then_it_leaves_the_step_pending_and_explores_a_sibling(self):
        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["a", "b", "deep", "finish"]}
        rig = Fixture()
        rig.screens = {**rig.screens, "deep": screen("Deep", "finish"), "finish": screen("Finish")}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "traversal": "dfs"}
            initial = crawl.run(rig, store, fixture, budget=2, **args)
            path = Path(initial["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            action = next(key for key in graph["actions"] if graph["actions"][key]["selector"] == "a")
            branch, = graph["screens"][start][action]
            deep_action = next(key for key in graph["actions"] if graph["actions"][key]["selector"] == "deep")
            deep, = graph["screens"][branch][deep_action]
            original_restore = crawl.Crawl.restore_frontier
            step = {"screen": start, "target": action, "nextScreen": branch}

            def restore(crawler, state, *options, **kwargs):
                if state == deep:
                    raise checkpoints.CheckpointDrift(step, deep)
                return original_restore(crawler, state, *options, **kwargs)

            rig.actions.clear()
            with patch.object(crawl.Crawl, "restore_frontier", restore):
                report = crawl.run(rig, store, fixture, budget=9, **args)
            self.assertEqual(rig.actions, ["a", "b"])
            self.assertEqual(len(report["restoreFailures"]), 1)
            self.assertEqual(report["restoreFailures"][0]["action"], action)
            repaired = json.loads(path.read_text())
            self.assertIn(action, repaired["replayPending"][start])
            self.assertEqual(len(repaired["replayDrift"]), 2)

            resumed = crawl.run(rig, store, fixture, budget=5, **args)
            self.assertEqual(resumed["coverage"]["pending"], 0)

    def test_given_nested_duplicate_labels_when_resolving_then_only_the_deepest_control_matches(self):
        action = {"verb": "tap-on", "strategy": "text", "selector": "Mobile checkout"}
        parent = {"label": "Mobile checkout", "locator": ":root > div:nth-child(1)"}
        child = {"text": "Mobile checkout", "locator": parent["locator"] + " > span:nth-child(1)"}
        other = {"text": "Mobile checkout", "locator": ":root > div:nth-child(2)"}
        rows = [parent, child, other]
        self.assertEqual(workflow.matching(rows, action), [child, other])

    def test_given_an_ios_text_that_wraps_the_same_text_when_resolving_then_it_counts_once(self) -> None:
        # Given the boxes iOS reports for a text, the text inside it, and another control with that label
        def text(x: int, width: int) -> dict:
            return {"AXLabel": "Over time", "frame": {"x": x, "y": 10, "width": width, "height": 20}}
        outer, inner, elsewhere = text(0, 100), text(0, 100), text(200, 100)

        # When a tap asks for the label, Then each place on the screen is offered once
        action = {"verb": "tap-on", "strategy": "text", "selector": "Over time"}
        self.assertEqual(workflow.matching([outer, inner], action), [inner])
        self.assertEqual(workflow.matching([outer, inner, elsewhere], action), [inner, elsewhere])

    def test_given_repeated_browser_ids_when_discovering_controls_then_each_unique_label_can_be_tapped(self):
        rows = [
            {"id": "ToolbarRemove", "role": "button", "label": label}
            for label in ("Remove Dedent", "Remove Indent", "Remove Other", "Remove Other")
        ]
        observation = {"dom": rows, "accessibility": [
            {"id": row["id"], "role": row["role"], "name": row["label"]} for row in rows
        ]}
        actions = workflow.controls(observation, [], ("Toolbar",), "browser")
        self.assertEqual(len(actions), 2)

        class ToolbarDriver:
            def __init__(self):
                self.removed = []

            def tap(self, strategy, selector):
                self.removed.append((strategy, selector))

        toolbar = ToolbarDriver()
        for action in actions.values():
            workflow.perform(toolbar, action, observation)

        self.assertEqual(toolbar.removed, [("text", "^Remove Dedent$"), ("text", "^Remove Indent$")])

    def test_given_open_symbol_bar_when_its_title_matches_a_declared_tap_then_only_unique_controls_are_eligible(self):
        toggle = {"id": "EditorSettingsSymbolBar", "role": "button", "label": "Symbol Bar"}
        title = {"id": "SymbolBarTitle", "text": "Symbol Bar"}
        declared = {"verb": "tap-on", "strategy": "text", "selector": "Symbol Bar"}
        before = {"dom": [toggle]}
        opened = {"dom": [toggle, title]}
        options = {"browser_ids": [re.compile("EditorSettingsSymbolBar")]}

        before_actions = workflow.controls(before, [declared], (), "browser", **options)
        opened_actions = workflow.controls(opened, [declared], (), "browser", **options)

        self.assertEqual(before_actions, opened_actions)
        self.assertEqual(workflow.deferred_actions(before, before_actions), [])
        self.assertEqual(workflow.deferred_actions(opened, opened_actions), [workflow.action_key(declared)])

    def test_given_a_saved_list_recreated_on_reset_when_crawled_then_its_label_and_checkpoint_are_reusable(self):
        def capture(timestamp, position=1, label="DFS saved-list journey"):
            control = f"AlgorithmsSavedList-list-{timestamp}-{position}"
            observation = {"dom": [{"id": control, "role": "button", "label": label}],
                           "accessibility": [{"id": control, "role": "button", "name": label}]}
            actions = workflow.controls(observation, [], (), "browser", discover_visible=True)
            checkpoint, _ = identity.identify("browser", observation, actions, {}, {})
            return checkpoint, list(actions.values())

        first, actions = capture(1797140323645)
        self.assertEqual(actions, [{"verb": "tap-on", "strategy": "text", "selector": "DFS saved-list journey"}])
        self.assertEqual(capture(1797140367337), (first, actions))
        self.assertNotEqual(capture(1797140367337, position=2)[0], first)
        self.assertNotEqual(capture(1797140367337, label="DFS saved-list journey, already in the list")[0], first)

    def test_given_an_editor_iframe_when_a_gesture_hits_its_contents_then_the_gesture_is_eligible(self):
        observation = {"dom": [{"id": "editor", "hitReachable": False, "gestureReachable": True}]}
        actions = {
            "tap": {"verb": "tap-on", "selector": "editor", "strategy": "id"},
            "swipe": {"verb": "swipe", "selector": "editor", "strategy": "id", "to": [30, 45]},
        }
        self.assertEqual(workflow.deferred_actions(observation, actions), ["tap"])

    def test_given_one_control_changes_when_crawled_then_only_its_action_reopens(self):
        class BuildOne(Fixture):
            screens = {**Fixture.screens, "a": screen("Original destination")}

            def element(self, strategy, selector):
                return {} if any(row.get("text") == selector for row in self.screens[self.current]["elements"]) else None

        class BuildTwo(BuildOne):
            screens = {**BuildOne.screens, "a": screen("Revised destination")}
            screens["start"] = screen("Start", "a", "b")
            screens["start"]["elements"][1]["text"] = "Updated button label"

        fixture = {"id": "test", "reset": "http://localhost/", "coverageRevision": "fixture-v1", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b")
        ]}
        prior = BuildOne()
        current = BuildTwo()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            plan = Path(root) / "completion.json"
            plan.write_text(json.dumps({"conditions": {"visible": {"text": "Original destination"}}}))
            before = crawl.run(prior, store, fixture, platform="browser", build="a", budget=5,
                               traversal="dfs", journey=("original", plan))
            crawl.run(prior, store, fixture, platform="browser", build="a", budget=5, traversal="dfs")
            baseline_path = Path(before["graph"])
            baseline = json.loads(baseline_path.read_text())
            after = crawl.run(current, store, fixture, platform="browser", build="b", from_build="a",
                              budget=1, traversal="dfs")
            self.assertEqual(current.actions, ["a"])
            self.assertEqual(after["coverage"]["inheritedVerified"], 1)
            graph = json.loads(Path(after["graph"]).read_text())
            stale, = after["staleInteractions"][graph["start"]].values()
            self.assertEqual(stale["journeys"], [{"journey": "original", "steps": [0]}])
            before_action_b = next(key for key in baseline["screens"][baseline["start"]] if key.startswith("b:"))
            destination_b, = baseline["screens"][baseline["start"]][before_action_b]
            replay = crawl.run(current, store, fixture, platform="browser", build="b", budget=1,
                               destination=destination_b)
            self.assertEqual(replay["replayedSteps"], 1)
            self.assertEqual(json.loads(baseline_path.read_text()), baseline)
        self.assertEqual(current.actions, ["a", "b"])

    def test_given_a_partial_crawl_when_resumed_then_it_expands_the_shallow_frontier_first(self):
        rig = Fixture()
        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep")
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            partial = crawl.run(rig, store, fixture, platform="browser", build="a", budget=1)
            self.assertEqual(partial["coverage"]["pending"], 2)
            result = crawl.run(rig, store, fixture, platform="browser", build="a", budget=10)
        self.assertEqual(rig.actions, ["a", "b", "a", "deep"])
        self.assertEqual(result["coverage"], {"states": 4, "attempted": 3, "pending": 0, "blocked": 0})

    def test_given_dfs_when_a_branch_has_a_child_then_it_runs_contiguously_before_the_sibling(self):
        class CountResets(Fixture):
            def __init__(self):
                super().__init__()
                self.resets = 0

            def open(self, url):
                self.resets += 1
                super().open(url)

        rig = CountResets()
        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep")
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            partial = crawl.run(rig, store, fixture, platform="browser", build="a", budget=2, traversal="dfs")
            self.assertEqual(partial["coverage"]["pending"], 1)
            self.assertEqual(rig.actions, ["a", "deep"])
            self.assertEqual(rig.resets, 1)
            finished = crawl.run(rig, store, fixture, platform="browser", build="a", budget=1, traversal="dfs")
        self.assertEqual(rig.actions, ["a", "deep", "b"])
        self.assertEqual(finished["coverage"], {"states": 4, "attempted": 3, "pending": 0, "blocked": 0})

    def test_given_dfs_reaches_a_frontier_by_a_shortcut_when_the_screen_is_live_then_it_keeps_using_it(self):
        shared = screen("Shared", "hold", "next")

        class Shortcuts(Fixture):
            screens = {"start": screen("Start", "a", "b"), "a": screen("Bridge", "deep"),
                       **dict.fromkeys(("b", "deep", "hold", "next"), shared)}

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep", "hold", "next")
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            args = {"platform": "browser", "build": "original", "traversal": "dfs"}
            seed = crawl.run(Shortcuts(), store, fixture, budget=10, **args)
            path = Path(seed["graph"])
            graph = json.loads(path.read_text())
            actions = next(actions for actions in graph["screens"].values()
                           if any(key.startswith("hold:") for key in actions))
            for outcome in actions.values():
                outcome.clear()
            path.write_text(json.dumps(graph))

            resumed = Shortcuts()
            crawl.run(resumed, store, fixture, budget=2, **args)
            self.assertEqual(resumed.actions, ["b", "hold", "next"])

    def test_given_a_cycle_when_selecting_the_depth_frontier_then_known_screens_are_not_revisited(self):
        from ui.domain.coverage import depth_frontier

        screens = {"root": {"a": {"child": {}}, "b": {}},
                   "child": {"back": {"root": {}}, "blocked": {}, "deep": {}}}
        current, action, route = depth_frontier(screens, "root", {("child", "blocked"): 2})
        self.assertEqual((current, action), ("child", "deep"))
        self.assertEqual(route, [{"screen": "root", "target": "a", "nextScreen": "child"}])

    def test_given_ranked_frontier_when_preferred_action_is_near_then_ranker_preserves_cost_and_reachability(self):
        from ui.domain.coverage import ranked_frontier

        screens = {
            "root": {"go": {"child": {}}, "fallback": {}},
            "child": {"continue": {"middle": {}}, "relevant": {}},
            "middle": {"continue": {"deep": {}}},
            "deep": {"relevant": {}},
        }
        self.assertEqual(
            ranked_frontier(screens, "root", {}, prefer=("relevant",)),
            ("child", "relevant", [{"screen": "root", "target": "go", "nextScreen": "child"}]),
        )
        self.assertEqual(
            ranked_frontier(screens, "root", {("child", "relevant"): 2}, prefer=("relevant",)),
            ("root", "fallback", []),
        )
        self.assertEqual(
            ranked_frontier(screens, "root", {}, prefer=("relevant",),
                            skipped_outcomes={("root", "go", "child")}),
            ("root", "fallback", []),
        )

    def test_given_live_ranked_actions_when_crawling_then_the_run_reuses_the_screen_and_returns_to_root_work(self):
        class LiveTasks(Fixture):
            screens = {"start": screen("Start", "a", "b"),
                       "a": screen("A", "work-1", "work-2", "work-3", "work-4"), "b": screen("B")}

            def tap(self, strategy, selector):
                previous = self.current
                super().tap(strategy, selector)
                if self.current.startswith("work-"):
                    self.current = previous

        fixture = {"id": "live-tasks", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key}
            for key in ("a", "b", "work-1", "work-2", "work-3", "work-4")
        ]}
        driver = LiveTasks()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            result = crawl.run(driver, store, fixture, platform="browser", build="a", budget=5, traversal="ranked")

        self.assertEqual(driver.actions, ["a", "work-1", "work-2", "work-3", "b"])
        self.assertEqual(result["coverage"]["pending"], 1)

    def test_given_a_live_shortcut_when_ranking_then_keep_the_rooted_witness_for_restore(self):
        from ui.domain.coverage import ranked_frontier

        screens = {
            "root": {"left": {"near": {}}, "right": {"start": {}}, "enter": {"live": {}}},
            "near": {"check": {}},
            "start": {"next": {"middle": {}}},
            "middle": {"next": {"deep": {}}},
            "live": {"shortcut": {"deep": {}}},
            "deep": {"check": {}},
        }
        shortcut = {"screen": "live", "target": "shortcut", "nextScreen": "deep"}
        self.assertEqual(
            ranked_frontier(screens, "root", {}, live_checkpoint="live"),
            ("deep", "check", [{"screen": "root", "target": "enter", "nextScreen": "live"}, shortcut]),
        )
        self.assertEqual(
            ranked_frontier(screens, "root", {}, live_checkpoint="live",
                            skipped_outcomes={("live", "shortcut", "deep")}),
            ("near", "check", [{"screen": "root", "target": "left", "nextScreen": "near"}]),
        )

    def test_given_swipe_recipe_when_its_handle_is_unique_then_dfs_records_and_replays_it(self):
        class SheetFixture(Fixture):
            screens = {"start": screen("Sheet", "SheetHandle"), "closed": screen("Closed")}

            def gesture(self, action, observation):
                self.actions.append(action["selector"])
                self.current = "closed"

        swipe = {"verb": "swipe", "strategy": "id", "selector": "SheetHandle", "to": [50, 95]}
        fixture = {"id": "sheet", "reset": "http://localhost/", "actions": [swipe]}
        driver = SheetFixture()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            result = crawl.run(driver, store, fixture, platform="browser", build="a", budget=5, traversal="dfs")
            graph = json.loads(Path(result["graph"]).read_text())
            destination = next(key for key in graph["screens"] if key != graph["start"])
            replay = crawl.run(driver, store, fixture, platform="browser", build="a", budget=1, destination=destination)
        self.assertEqual(driver.actions, ["SheetHandle", "SheetHandle"])
        self.assertEqual(replay["replayedSteps"], 1)
        self.assertFalse(workflow.controls(screen("Sheet", "SheetHandle", "SheetHandle"), [swipe], (), "browser"))
        self.assertFalse(workflow.controls(screen("Closed"), [swipe], (), "browser"))

    def test_given_a_moved_handle_when_replayed_then_swipe_starts_at_its_current_bounds(self):
        from ui.infrastructure.driver import HarnessDriver

        calls = []
        driver = HarnessDriver("wf", "browser", "fixture")
        driver._run = lambda *args: calls.append(args) or {"bounds": {"cx": 42.6, "cy": 410.2}}
        driver.gesture({"verb": "swipe", "strategy": "id", "selector": "SheetHandle", "to": [50, 95]}, {})
        self.assertEqual(calls, [
            ("get-element", "--id", "^SheetHandle$"),
            ("swipe", "43,410", "50%,95%", "--duration", "400"),
        ])

    def test_given_repeated_drag_handles_when_scoped_to_a_row_then_only_its_handle_is_used(self):
        action = {"verb": "swipe", "strategy": "id", "selector": "Handle", "within": "Row-2", "to": [90, 62]}
        crawl.validate_fixture({"id": "rows", "reset": "http://localhost/", "actions": [action]})
        rows = [
            {"id": "Row-1", "locator": "app :: main > div:nth-child(1)"},
            {"id": "Handle", "locator": "app :: main > div:nth-child(1) > span", "gestureReachable": False},
            {"id": "Row-2", "locator": "app :: main > div:nth-child(2)"},
            {"id": "Handle", "locator": "app :: main > div:nth-child(2) > span", "gestureReachable": True},
        ]
        observation = {"dom": rows, "accessibility": []}
        offered = workflow.controls(observation, [action], (), "browser")
        self.assertEqual(list(offered.values()), [action])
        self.assertEqual(workflow.deferred_actions(observation, offered), [])
        self.assertFalse(workflow.controls({"dom": rows[:2], "accessibility": []}, [action], (), "browser"))
        self.assertFalse(workflow.controls({"dom": [*rows, rows[-1]], "accessibility": []}, [action], (), "browser"))

        calls = []
        driver = HarnessDriver("wf", "browser", "fixture")
        driver._run = lambda *args: calls.append(args) or {"bounds": {"cx": 355, "cy": 434}}
        driver.gesture(action, observation)
        self.assertEqual(calls, [
            ("get-element", "--css", '[data-testid="Row-2"] [data-testid="Handle"]'),
            ("swipe", "355,434", "90%,62%", "--duration", "400"),
        ])

    def test_given_a_scoped_drag_when_both_rows_move_then_replay_uses_their_live_bounds(self) -> None:
        from unittest.mock import patch
        from ui.infrastructure.driver import HarnessDriver

        action = {"verb": "swipe", "strategy": "id", "selector": "Handle", "within": "Row-2", "toId": "Row-1"}
        crawl.validate_fixture({"id": "rows", "reset": "http://localhost/", "actions": [action]})
        rows = [
            {"id": "Row-1", "locator": "app :: main > div:nth-child(1)"},
            {"id": "Row-2", "locator": "app :: main > div:nth-child(2)"},
            {"id": "Handle", "locator": "app :: main > div:nth-child(2) > span", "gestureReachable": True},
        ]
        observation = {"dom": rows, "accessibility": []}
        self.assertEqual(list(workflow.controls(observation, [action], (), "browser").values()), [action])
        self.assertFalse(workflow.controls({"dom": rows[1:], "accessibility": []}, [action], (), "browser"))
        with patch.object(HarnessDriver, "_run", side_effect=[
            {"bounds": {"cx": 355.4, "cy": 434.2}}, {"bounds": {"cx": 220, "cy": 365.3}}, {},
        ]) as run:
            HarnessDriver("wf", "browser", "fixture").gesture(action, observation)
        self.assertEqual([call.args for call in run.call_args_list], [
            ("get-element", "--css", '[data-testid="Row-2"] [data-testid="Handle"]'),
            ("get-element", "--id", "^Row-1$"),
            ("swipe", "355,434", "220,365", "--duration", "400"),
        ])

    def test_given_an_occluded_label_when_resuming_then_only_the_reachable_settings_control_is_tapped(self):
        action = {"verb": "tap-on", "strategy": "text", "selector": "Settings"}
        key = workflow.action_key(action)
        locator = ":root > body:nth-child(2) > button:nth-child(2)"

        class Menus(Fixture):
            reachable = False

            def observe_for_path(self):
                if self.current == "settings":
                    return {"route": "/settings", "dom": [], "accessibility": []}
                return {"route": "/home", "dom": [
                    {"label": "Settings", "locator": ":root > body:nth-child(2) > button:nth-child(1)",
                     "frame": "app", "hitReachable": False},
                    {"label": "Settings", "locator": locator, "frame": "app", "hitReachable": self.reachable,
                     "html": '<div role="button" aria-label="Settings">'},
                ], "accessibility": []}

            def tap(self, strategy, selector, *, css=None):
                self.actions.append((strategy, selector, css))
                self.current = "settings"

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [action]}
        options = {"platform": "browser", "build": "original", "budget": 1, "traversal": "ranked"}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = Menus()
            initial = crawl.run(driver, store, fixture, **options)
            path = Path(initial["graph"])
            graph = json.loads(path.read_text())
            start = graph["start"]
            original_failure = "crawl: Selector 'Settings' is missing or ambiguous"
            graph["blocked"][start] = {key: original_failure}
            path.write_text(json.dumps(graph))

            driver.reachable = True
            crawl.run(driver, store, fixture, **options)
            self.assertEqual(driver.actions, [("text", "^Settings$", locator)])
            graph = json.loads(path.read_text())
            self.assertEqual(graph["start"], start)
            self.assertEqual(graph["historicalActionFailures"][start][key], original_failure)
            self.assertNotIn(key, graph["blocked"][start])
            self.assertEqual(len(graph["screens"][start][key]), 1)

            view = {"dom": [
                {"label": "Settings", "locator": locator, "frame": "app", "hitReachable": True},
                {"label": "Settings", "locator": ":root > body:nth-child(2) > button:nth-child(1)",
                 "frame": "app", "hitReachable": True},
            ], "accessibility": []}
            self.assertEqual(workflow.deferred_actions(view, {key: action}), [key])
            with self.assertRaisesRegex(DriverError, "missing or ambiguous"):
                workflow.perform(driver, action, view)
            self.assertEqual(len(driver.actions), 1)

            view["dom"][0]["html"] = '<div aria-label="Settings">'
            view["dom"][1]["hitReachable"] = False
            self.assertEqual(workflow.deferred_actions(view, {key: action}), [key])

    def test_given_matching_labels_in_two_panels_when_tap_is_scoped_then_only_the_header_is_used(self):
        action = {"verb": "tap-on", "strategy": "text", "selector": "Settings", "within": "FeedHeader"}
        crawl.validate_fixture({"id": "feed", "reset": "http://localhost/", "actions": [action]})
        observation = {"dom": [
            {"id": "FeedHeader", "locator": "app :: main > header"},
            {"label": "Settings", "locator": "app :: main > header > button"},
            {"text": "Settings", "locator": "app :: main > header > button > span"},
            {"label": "Settings", "locator": "app :: nav > button"},
        ], "accessibility": []}
        self.assertEqual(list(workflow.controls(observation, [action], (), "browser").values()), [action])
        self.assertFalse(workflow.controls(observation, [action], (), "ios"))

        calls = []
        driver = HarnessDriver("wf", "browser", "fixture")
        driver._run = lambda *args: calls.append(args)
        workflow.perform(driver, action, observation)
        self.assertEqual(calls, [("tap-on", "--text", "^Settings$", "--css", '[data-testid="FeedHeader"] *')])

    def test_given_an_accessible_row_outside_the_viewport_when_discovered_then_its_tap_waits_for_scroll(self):
        row = {"id": "TestsRow-13", "role": "button", "name": "Fixture test"}
        clipped = {"dom": [{"id": "TestsList"}], "accessibility": [row]}
        visible = {"dom": [*clipped["dom"], {"id": row["id"], "hitReachable": True}], "accessibility": [row]}
        before = workflow.controls(clipped, [], ("TestsRow-",), "browser")
        after = workflow.controls(visible, [], ("TestsRow-",), "browser")
        key, = before
        self.assertEqual(after, before)
        self.assertEqual(workflow.deferred_actions(clipped, before), [key])
        self.assertEqual(workflow.deferred_actions(visible, after), [])

    def test_given_a_menu_covers_back_when_crawling_then_back_waits_for_the_menu_to_close(self):
        back = {"id": "CollectionBack", "label": "Back", "hitReachable": False}
        covered = {"dom": [back], "accessibility": []}
        exposed = {"dom": [{**back, "hitReachable": True}], "accessibility": []}
        actions = workflow.controls(covered, [{"verb": "back"}], (), "browser")
        key, = actions
        self.assertEqual(workflow.deferred_actions(covered, actions), [key])
        self.assertEqual(workflow.deferred_actions(exposed, actions), [])

    def test_given_occluded_controls_when_crawled_then_they_stay_pending_without_a_tap(self):
        class Covered(Fixture):
            def observe_for_path(self):
                observation = super().observe_for_path()
                return {"dom": [{**row, "hitReachable": row.get("id") != "a"} for row in observation["elements"]],
                        "accessibility": []}

        driver = Covered()
        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b")
        ]}
        with tempfile.TemporaryDirectory() as root:
            result = crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="a", budget=10)
        self.assertEqual(driver.actions, ["b"])
        self.assertEqual(result["coverage"], {"states": 2, "attempted": 1, "pending": 1,
                                             "blocked": 0, "deferredOccluded": 1})

    def test_given_a_named_journey_when_its_checks_pass_then_dfs_saves_and_replays_its_route(self):
        class Visible(Fixture):
            def element(self, strategy, selector):
                return {} if any(row.get("text") == selector for row in self.screens[self.current]["elements"]) else None

        driver = Visible()
        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep")
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            plan = Path(root) / "completion.json"
            plan.write_text(json.dumps({"conditions": {"visible": {"text": "Deep"}}}))
            options = {"platform": "browser", "build": "a", "budget": 10, "traversal": "dfs",
                       "journey": ("reach deep", plan)}
            report = crawl.run(driver, store, fixture, **options)
            self.assertEqual(driver.actions, ["a", "deep"])
            self.assertTrue(report["journey"]["met"])
            self.assertEqual(report["coverage"]["pending"], 1)
            replay = crawl.run(driver, store, fixture, destination=report["journey"]["screen"], **options)
            self.assertTrue(replay["journey"]["met"])
            self.assertEqual(replay["route"], report["journey"]["route"])

    def test_given_compatible_roots_when_they_converge_then_verified_edges_are_reused_and_rebased(self):
        class Roots(Fixture):
            screens = {"first": screen("First", "a"), "second": screen("Second", "b"),
                       "shared": screen("Shared", "finish"), "done": screen("Done")}

            def open(self, url):
                self.current = url.rsplit("/", 1)[-1]

            def tap(self, strategy, selector):
                name = selector.strip("^$")
                self.actions.append(name)
                self.current = "done" if name == "finish" else "shared"

        actions = [{"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "finish")]
        options = dict(platform="browser", build="build", budget=10, traversal="dfs")
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = Roots()
            first = {"id": "first", "reset": "http://localhost/first", "coverageGroup": "same-state", "actions": actions}
            second = {**first, "id": "second", "reset": "http://localhost/second"}
            original = crawl.run(driver, store, first, **options)
            resumed = crawl.run(driver, store, second, **options)
            self.assertEqual(driver.actions, ["a", "finish", "b"])
            self.assertEqual(resumed["coverage"]["sharedVerified"], 1)
            graph = json.loads(Path(original["graph"]).read_text())
            destination = next(key for key, actions in graph["screens"].items() if not actions)
            replay = crawl.run(driver, store, second, destination=destination, **options)
            self.assertEqual(driver.actions[-2:], ["b", "finish"])
            self.assertEqual(replay["replayedSteps"], 2)

    def test_given_volatile_markup_when_fingerprinted_then_semantic_screen_and_state_determine_identity(self):
        from ui.domain.identity import identify

        def fingerprint(text, state, *, role="heading", position=10):
            observation = {"elements": [
                {"text": text, "role": role, "frame": {"x": position}, "html": str(position)}
            ]}
            return identify("browser", observation, {}, {}, state)[0]

        first = fingerprint("Task at 2026-12-11T12:09:10Z", {"mode": "empty"})
        second = fingerprint("Task at 2026-12-11T18:24:54Z", {"mode": "empty"}, position=20)
        self.assertEqual(first, second)
        self.assertNotEqual(first, fingerprint("Task at 2026-12-11T12:09:10Z", {"mode": "ready"}))
        self.assertNotEqual(first, fingerprint("Task at 2026-12-11T12:09:10Z", {"mode": "empty"}, role="alert"))
        self.assertNotEqual(first, fingerprint("Retry", {"mode": "empty"}))

    def test_given_unbounded_editor_text_when_crawled_then_dfs_reaches_the_dirty_buffer_exit(self):
        class Editor(Fixture):
            def open(self, url):
                self.edits = 0
                self.left = False

            def observe_for_path(self):
                if self.left:
                    return {"route": "/editor/unsaved", "accessibility": [],
                            "dom": [{"role": "dialog", "text": "Keep editing?"}]}
                buffer = "#" * self.edits
                return {"route": "/editor", "accessibility": [], "dom": [
                    {"text": "Unsaved" if buffer else "Saved"},
                    {"id": "CodeEditorText", "text": buffer},
                    *({"frame": "editor", "text": "#"} for _ in buffer),
                    {"id": "insert"}, {"id": "leave"},
                ]}

            def tap(self, strategy, selector):
                name = selector.strip("^$")
                self.actions.append(name)
                if name == "insert":
                    self.edits += 1
                else:
                    self.left = True

        driver = Editor()
        fixture = {"id": "editor", "reset": "http://localhost/editor",
                   "fingerprintIgnoreText": {"ids": ["CodeEditorText"], "unlabeledFrames": ["editor"]},
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": name} for name in ("insert", "leave")]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            result = crawl.run(driver, store, fixture, platform="browser", build="build", budget=3, traversal="dfs")
            graph = json.loads(Path(result["graph"]).read_text())
            self.assertEqual(driver.actions, ["insert", "insert", "leave"])
            self.assertEqual(result["coverage"]["states"], 3)
            dirty = next(fingerprint for fingerprint, row in graph["identities"].items()
                         if row["route"] == "/editor" and fingerprint != graph["start"])
            digest = graph["observations"][dirty]
            raw = json.loads((store.directory / "observations" / f"{digest}.json").read_text())
            self.assertIn({"id": "CodeEditorText", "text": "#"}, raw["elements"]["dom"])

    def test_given_a_slow_harness_when_reading_a_screen_then_two_observations_can_agree(self):
        class SlowHarness(Fixture):
            elapsed = 0

            def observe_for_path(self):
                self.elapsed += 6
                return super().observe_for_path()

        harness = SlowHarness()
        fixture = {"id": "slow", "reset": "http://localhost/", "settleMs": 250,
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": "a"}]}
        with tempfile.TemporaryDirectory() as root, patch.object(crawl, "monotonic", lambda: harness.elapsed):
            result = crawl.run(harness, PathStore(Path(root)), fixture, platform="browser", build="build",
                               budget=1, traversal="dfs")
        self.assertEqual(harness.actions, ["a"])
        self.assertEqual(result["coverage"]["states"], 2)

    def test_given_a_prior_build_when_a_branch_changes_then_the_old_routes_stale_and_sibling_reverifies(self):
        class Changed(Fixture):
            screens = {**Fixture.screens, "a": screen("Changed A")}

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "deep")
        ]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            old = crawl.run(Fixture(), store, fixture, platform="browser", build="old", budget=10)
            previous = Path(old["graph"]).read_bytes()
            new = crawl.run(Changed(), store, fixture, platform="browser", build="new",
                            budget=10, from_build="old")
            self.assertEqual(Path(old["graph"]).read_bytes(), previous)
        self.assertEqual(new["comparison"]["reverified"], 1)
        self.assertEqual(len(new["comparison"]["stale"]), 2)
        transition, dependent = new["comparison"]["stale"]
        self.assertEqual(transition["reason"], "transition changed")
        self.assertEqual(dependent["reason"], "checkpoint changed")
        self.assertEqual(dependent["route"][0]["target"], transition["action"])

    def test_given_fixture_receipts_when_state_is_read_then_only_current_allowlisted_fields_affect_identity(self):

        with tempfile.TemporaryDirectory() as root:
            file = Path(root) / "state.jsonl"
            def event(run_id, mode):
                return {"kind": "state", "projection": "agent/1", "runId": run_id,
                        "after": {"mode": mode, "other": "ignored"}}
            file.write_text(json.dumps(event("mine", "old")) + "\n")
            projection = Projection({"path": str(file), "runId": "mine", "projection": "agent/1", "fields": ["mode"]})
            projection.mark()
            self.assertEqual(projection.read(), {})
            with file.open("a") as out:
                out.write(json.dumps(event("mine", "empty")) + "\n")
                out.write(json.dumps(event("another-run", "active")) + "\n")
            self.assertEqual(projection.read(), {"mode": "empty"})

    def test_given_a_rejected_action_when_recovery_runs_then_original_failure_and_assisted_edge_are_saved(self):
        from ui.infrastructure.driver import DriverError

        class Rejects(Fixture):
            def tap(self, strategy, selector):
                if selector == "^a$":
                    raise DriverError("tap-on", "fixture rejected a")
                return super().tap(strategy, selector)

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b")
        ]}
        with tempfile.TemporaryDirectory() as root:
            result = crawl.run(Rejects(), PathStore(Path(root)), fixture, platform="browser", build="a",
                               budget=5, choose=lambda _, options: options[0])
            graph = json.loads(Path(result["graph"]).read_text())
        self.assertEqual(result["coverage"], {"states": 2, "attempted": 1, "blocked": 1, "pending": 0})
        self.assertEqual(len(graph["recoveries"]), 1)
        self.assertTrue(graph["recoveries"][0]["failed"].startswith("a:"))
        self.assertTrue(graph["recoveries"][0]["action"].startswith("b:"))

    def test_given_recovery_reaches_the_named_outcome_when_crawled_then_siblings_are_left_pending(self):
        class Recovers(Fixture):
            screens = {**Fixture.screens, "start": screen("Start", "a", "b", "c"), "c": screen("C")}

            def tap(self, strategy, selector):
                if selector == "^a$":
                    raise DriverError("tap-on", "fixture rejected a")
                return super().tap(strategy, selector)

            def element(self, strategy, selector):
                return {} if any(row.get("text") == selector for row in self.screens[self.current]["elements"]) else None

        fixture = {"id": "test", "reset": "http://localhost/", "actions": [
            {"verb": "tap-on", "strategy": "id", "selector": key} for key in ("a", "b", "c")
        ]}
        driver = Recovers()
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            plan = Path(root) / "completion.json"
            plan.write_text(json.dumps({"conditions": {"visible": {"text": "B"}}}))
            result = crawl.run(driver, store, fixture, platform="browser", build="a", budget=5, traversal="dfs",
                               choose=lambda _, options: options[0], journey=("recover to B", plan))
        self.assertTrue(result["journey"]["met"])
        self.assertEqual(driver.actions, ["b"])
        self.assertEqual(result["coverage"]["pending"], 1)

    def test_given_visible_controls_when_discovered_then_the_fixture_prefix_selects_a_safe_action(self):
        class Discover(Fixture):
            screens = {"start": screen("Start", "fixture-a", "other"), "a": screen("A")}

            def tap(self, strategy, selector):
                self.actions.append(selector)
                self.current = "a"

        fixture = {"id": "test", "reset": "http://localhost/", "discover": ["fixture-"]}
        driver = Discover()
        with tempfile.TemporaryDirectory() as root:
            result = crawl.run(driver, PathStore(Path(root)), fixture, platform="browser", build="a", budget=10)
        self.assertEqual(driver.actions, ["^fixture-a$"])
        self.assertEqual(result["coverage"]["attempted"], 1)

    def test_given_browser_discovery_when_controls_are_visible_then_only_unique_tap_targets_are_offered(self):
        observation = {
            "dom": [{"id": "open-menu"}, {"text": "Show projects"}, {"text": "Delete"},
                    {"text": "Duplicate"}, {"text": "Duplicate"}, {"label": "Search"}],
            "accessibility": [{"role": "button", "id": "open-menu", "name": "Menu"},
                              {"role": "link", "name": "Show projects"},
                              {"role": "button", "name": "Delete"},
                              {"role": "button", "name": "Duplicate"},
                              {"role": "button", "name": "Below fold"},
                              {"role": "textbox", "name": "Search"}],
        }
        actions = workflow.controls(observation, [], (), "browser", discover_visible=True, exclude_labels=("Delete",))
        self.assertEqual({(action["strategy"], action["selector"]) for action in actions.values()},
                         {("id", "open-menu"), ("text", "Show projects")})

    def test_given_a_fixture_with_screenshots_when_crawled_then_root_and_reached_screens_have_evidence(self):

        class Capture(Fixture):
            def screenshot(self, path):
                path.write_bytes(b"fixture screenshot")

        fixture = {"id": "test", "reset": "http://localhost/", "screenshots": True,
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": "a"}]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            result = crawl.run(Capture(), store, fixture, platform="browser", build="a", budget=10)
            graph = json.loads(Path(result["graph"]).read_text())
            root_evidence = graph["startEvidence"]
            destinations = graph["screens"][graph["start"]][workflow.action_key(fixture["actions"][0])]
            evidence = [root_evidence, *destinations.values()]
            self.assertEqual(len({entry["screenshot"] for entry in evidence}), 2)
            for entry in evidence:
                self.assertTrue((store.directory / entry["screenshot"]).is_file())
                self.assertTrue((store.directory / "observations" / (entry["observation"] + ".json")).is_file())

    def test_given_a_changed_reset_when_crawled_then_pending_actions_and_both_screens_are_saved(self):

        class ChangingReset(Fixture):
            def open(self, url):
                self.current = "a" if hasattr(self, "current") else "start"

            def screenshot(self, path):
                path.write_bytes(b"fixture screenshot")

        fixture = {"id": "test", "reset": "http://localhost/", "screenshots": True,
                   "actions": [{"verb": "tap-on", "strategy": "id", "selector": name} for name in ("a", "b")]}
        with tempfile.TemporaryDirectory() as root:
            store = PathStore(Path(root))
            driver = ChangingReset()
            report = crawl.run(driver, store, fixture, platform="browser", build="a", budget=10)
            graph = json.loads(Path(report["graph"]).read_text())
            self.assertEqual(driver.actions, [])
            self.assertEqual(report["coverage"], {"states": 2, "attempted": 0, "pending": 2, "blocked": 0})
            drift = report["stopReason"]
            self.assertEqual(drift["kind"], "fixture-reset-drift")
            for fingerprint in (drift["expected"], drift["observed"]):
                self.assertTrue((store.directory / graph["screenEvidence"][fingerprint]["screenshot"]).is_file())

    def test_given_platform_back_capabilities_when_crawling_then_each_uses_a_supported_action(self):
        from ui.infrastructure.driver import HarnessDriver

        calls = []
        action = {"verb": "back"}
        for platform in ("browser", "ios", "android"):
            with self.subTest(platform=platform):
                driver = HarnessDriver("wf", platform, "fixture")
                driver._run = lambda *values: calls.append(values)
                available = workflow.controls(screen("Second", "Back"), [action], (), platform)
                self.assertEqual(len(available), 1)
                driver.gesture(action, {})
                if platform == "android":
                    self.assertEqual(calls[-1], ("back",))
                else:
                    self.assertEqual(calls[-1], ("tap-on", "--text", "^Back$"))
                    self.assertEqual(workflow.controls(screen("Root"), [action], (), platform), {})

    def test_given_generated_control_ids_when_discovered_then_stable_labels_keep_paths_replayable(self):
        from ui.domain.identity import identify

        def observe(identifier):
            return {"elements": [{"role": "button", "id": f"fixture-{identifier}", "text": "Open"}]}

        first = observe("9f2271e8-c5e4-4a81-bd40-8775fc11fe96")
        second = observe("080f014b-ca2c-4ac4-a769-b3c9f120d0c0")
        a = workflow.controls(first, [], ("fixture-",), "browser")
        b = workflow.controls(second, [], ("fixture-",), "browser")
        self.assertEqual(list(a.values()), [{"verb": "tap-on", "strategy": "text", "selector": "Open"}])
        self.assertEqual(a, b)
        self.assertEqual(identify("browser", first, a, {}, {})[0], identify("browser", second, b, {}, {})[0])
