import unittest

from fuzzer.domain.action_priority import Candidate, Observation, PriorityIndex, RuntimeControl, prioritize
from fuzzer.domain.coverage import ranked_frontier


class ActionPriorityTests(unittest.TestCase):
    def test_given_a_shared_selector_when_ranked_then_cost_and_coverage_are_scoped_to_its_route(self) -> None:
        control: RuntimeControl = {"strategy": "id", "selector": "Continue", "verb": "tap-on"}
        cases = [
            Candidate("detail", "/details/[id]", control, "Detail.tsx", "resolved", "navigation"),
            Candidate("edit", "/edit", control, "Edit.tsx", "resolved", "state"),
            Candidate("unavailable", "/settings", None, "Settings.tsx", "unresolved", "control"),
        ]
        history = [Observation("/details/123", control, 1_000, 2)]

        rows = prioritize(cases, history, {"Edit.tsx"})

        self.assertEqual([row["candidate"] for row in rows], ["edit", "detail", "unavailable"])
        self.assertEqual(rows[0]["weights"], {"userImpact": 4, "coverageGap": 4, "changedCode": 4})
        self.assertEqual(rows[1]["observedTransitions"], 1)
        self.assertEqual(rows[1]["estimatedMs"], 2_300)
        index = PriorityIndex(rows)
        self.assertEqual(index.score("/mla-tamagui/details/321", control), rows[1]["score"])
        self.assertEqual(index.score("/other", control), 0)
        self.assertEqual(index.score("/edit", {**control, "verb": "input-text"}), 0)

    def test_given_ranked_and_unranked_controls_when_scheduled_then_both_can_be_explored(self) -> None:
        screens = {"root": {"a-ordinary": {}, "z-priority": {}}}

        def score(screen: str, action: str) -> float:
            return 5.0 if (screen, action) == ("root", "z-priority") else 0.0

        self.assertEqual(ranked_frontier(screens, "root", {}), ("root", "a-ordinary", []))
        self.assertEqual(ranked_frontier(screens, "root", {}, score=score), ("root", "z-priority", []))
        self.assertEqual(
            ranked_frontier(screens, "root", {}, score=score, reserve_unranked=True), ("root", "a-ordinary", []),
        )
