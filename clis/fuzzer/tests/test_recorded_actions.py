import unittest

from fuzzer.domain.action_priority import RuntimeControl
from fuzzer.domain.recorded_actions import ActionIndex, MappedAction, RecordedAction


class RecordedActionsTests(unittest.TestCase):
    def test_given_alternative_destinations_when_a_path_replays_then_each_candidate_keeps_its_own_status(self) -> None:
        control: RuntimeControl = {"selector": "Continue", "strategy": "id", "verb": "tap-on"}
        index = ActionIndex([
            MappedAction("first", "/list", "/details/[id]", "route", control),
            MappedAction("second", "/list", "/search", "route", control),
            MappedAction("other-screen", "/other", "/details/[id]", "route", control),
        ])

        result = index.match(RecordedAction("/list", "/details/1", "one", "two", control, True, True))

        self.assertEqual(result, [
            {"candidate": "first", "status": "replay-verified"},
            {"candidate": "second", "status": "inferred"},
        ])
        self.assertEqual(
            index.match(RecordedAction("/list", "/elsewhere", "one", "two", control, True, True)),
            [{"candidate": "first", "status": "deviating"}, {"candidate": "second", "status": "deviating"}],
        )

    def test_given_a_same_route_control_when_only_an_expected_step_exists_then_it_stays_inferred(self) -> None:
        control: RuntimeControl = {"selector": "Search", "strategy": "id", "verb": "input-text"}
        index = ActionIndex([MappedAction("query", "/list", "/list", "state", control)])

        pending = index.match(RecordedAction("/list", "/list", "one", "two", control, False, False))
        observed = index.match(RecordedAction("/list", "/list", "one", "two", control, True, False))
        replay = index.match(RecordedAction("/list", "/list", "one", "two", control, True, True))
        unmatched = index.match(RecordedAction("/other", "/other", "one", "two", control, True, True))

        self.assertEqual(pending, [{"candidate": "query", "status": "inferred"}])
        self.assertEqual(observed, [{"candidate": "query", "status": "observed"}])
        self.assertEqual(replay, [{"candidate": "query", "status": "replay-verified"}])
        self.assertEqual(unmatched, [])
