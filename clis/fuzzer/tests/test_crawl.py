import tempfile
import unittest
from pathlib import Path

from fuzzer import crawl
from fuzzer.paths import PathStore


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
