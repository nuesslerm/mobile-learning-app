import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
from fuzzer.application.checkpoints import CheckpointError, restore_route, restore_state, save_state
from fuzzer.domain.checkpoints import candidates, capture_route, remember


class CheckpointTests(unittest.TestCase):
    def test_restore_matches_semantic_controls_and_destination(self):
        # Given recorded control names and an equivalent screen with different live refs.
        route = capture_route([{"screen": "menu", "target": "Open", "nextScreen": "panel"}])
        screen = [("menu", {"e7": "Open"})]

        def tap(ref):
            self.assertEqual(ref, "e7")
            screen[0] = ("panel", {})

        # When restoring the recorded route, then the live ref reaches the verified screen.
        self.assertEqual(restore_route(route, lambda: screen[0], tap, lambda: None), "panel")

    def test_stale_route_sends_no_input(self):
        # Given a route from a different start, when restoring, then no input is sent.
        route = [{"screen": "start", "target": "Open", "nextScreen": "end"}]
        with self.assertRaises(CheckpointError):
            restore_route(route, lambda: ("other", {"e7": "Open"}), lambda _: self.fail("unexpected tap"), lambda: None, wait_seconds=0)

    def test_state_adapter_only_accepts_its_version_and_string_parameters(self):
        # Given an adapter that exports its own string parameters.
        class Adapter:
            name = "example/1"
            def save(self, value):
                return {"view": value}
            def restore(self, target, params):
                target.append(params["view"])

        # When restoring the portable state, then only its owning adapter receives the data.
        adapter = Adapter()
        snapshot = save_state(adapter, "detail")
        target = []
        restore_state(adapter, target, snapshot)
        self.assertEqual(target, ["detail"])
        with self.assertRaises(CheckpointError):
            restore_state(adapter, target, {"adapter":"example/2", "params":{"view":"different"}})
        with self.assertRaises(CheckpointError):
            restore_state(adapter, target, {"adapter":"example/1", "params":{"view": {"raw": "data"}}})
        self.assertEqual(target, ["detail"])

    def test_inventory_deduplicates_and_is_bounded(self):
        # Given two routes ending on one screen, when saving both, then only the shortest survives.
        index = {}
        start = {"seed": "empty"}
        long = [
            {"screen": "a", "target": "One", "nextScreen": "b"},
            {"screen": "b", "target": "Two", "nextScreen": "c"},
        ]
        short = [{"screen": "a", "target": "Direct", "nextScreen": "c"}]
        remember(index, "fixture", start, long)
        remember(index, "fixture", start, short)
        self.assertEqual(len(index), 1)
        self.assertEqual(next(iter(index.values()))["route"], short)
        persistent = remember(index, "fixture", start, state={"adapter":"demo/1","params":{"view":"home"}}, limit=2)
        self.assertIsNotNone(persistent)
        self.assertIsNone(remember(index, "fixture", start, state={"adapter":"demo/1","params":{"view":"new"}}, limit=2))
        ordered = list(candidates(index, "fixture", set()))
        self.assertEqual(ordered[0][0], persistent)
        self.assertEqual(len(list(candidates(index, "fixture", {persistent}))), 1)
        self.assertEqual(list(candidates(index, "other-fixture", set())), [])


if __name__ == "__main__":
    unittest.main()
