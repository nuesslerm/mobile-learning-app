import unittest
from unittest.mock import patch

from fuzzer.infrastructure.navigation_priority import rank


def candidate(index):
    return {
        "id": str(index), "runnable": True, "kind": "sidebar-child-return", "route": "/root",
        "target": f"/root/{index}",
        "entry": {"selector": {"value": "entry"}, "source": {"path": "entry.tsx"}},
        "interaction": {"selector": {"value": f"child-{index}"}, "source": {"path": f"child-{index}.tsx"}},
    }


class NavigationPriorityTests(unittest.TestCase):
    def test_given_observed_regression_when_ranked_then_it_is_first_and_unseen_check_has_a_slot(self):
        plan = {"checks": [candidate(i) for i in range(7)]}
        seen = {"crawl": "one", "source": "before", "action": "click", "destination": "after",
                "durationMs": 150, "restoreSteps": 1}
        history = {(f"child-{i}", "/root", f"/root/{i}"): [seen] for i in range(6)}
        routes = {f"/root/{i}" for i in range(7)}
        with patch("fuzzer.infrastructure.navigation_priority.evidence", return_value=(history, {("entry", "child-4")}, routes)):
            ordered = rank(plan, task_routes=["/root/4"], changed=["child-3.tsx"], limit=5)
        self.assertEqual(ordered[0]["id"], "4")
        self.assertEqual(ordered[0]["priorTransitions"], [seen])
        self.assertEqual(ordered[0]["priority"]["weights"]["regression"], 8)
        self.assertEqual(ordered[1]["id"], "3")
        self.assertEqual(ordered[-1]["id"], "6")
        self.assertEqual(ordered[-1]["selection"], "unseen-action")
