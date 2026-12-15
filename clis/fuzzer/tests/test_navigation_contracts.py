import unittest
from unittest.mock import Mock, call

from fuzzer.infrastructure.driver import HarnessDriver
from fuzzer.application.navigation_contracts import verify_sidebar_child
from fuzzer.infrastructure.analysis import plan


def action(identity, kind, route, target=None, *, entry=None, event=None):
    return {
        "id": identity, "action": kind, "route": route, "target": target, "entryMode": entry,
        "event": event, "selector": {"strategy": "id", "value": identity},
        "source": {"path": "app.tsx", "line": 1, "column": 1},
    }


class NavigationContractTests(unittest.TestCase):
    def setUp(self):
        self.mapping = {
            "schema": "fuzzer-interaction-map/1",
            "routes": [
                {"route": "/settings", "dynamic": False},
                {"route": "/settings/about", "dynamic": False},
                {"route": "/settings/[section]", "dynamic": True},
            ],
            "interactions": [
                action("DrawerSettings", "sidebar-select", None, "/settings", entry="sidebar"),
                action("Account", "push", None, "/settings", entry="open-drawer"),
                action("About", "link", "/settings", "/settings/about"),
                action("Header", "back", "/settings", "/", event="onBack"),
                action("Picker", "sheet-open", "/settings", "Sheet", event="onPress"),
            ],
        }
        self.plan = plan(self.mapping)

    def test_given_sidebar_and_account_entries_when_planned_then_return_contracts_are_distinct(self):
        risks = self.plan["risks"]
        self.assertEqual(len(risks), 1)
        self.assertEqual(risks[0]["entry"]["candidate"], "DrawerSettings")
        self.assertEqual(risks[0]["certainty"], "runtime-dependent")
        checks = self.plan["checks"]
        account = next(row for row in checks if row["kind"] == "drawer-push-return")
        self.assertEqual(account["entry"]["candidate"], "Account")
        sheet = next(row for row in checks if row["kind"] == "sheet-dismiss")
        self.assertEqual(sheet["target"], "Sheet")
        dynamic = next(row for row in checks if row["route"] == "/settings/[section]")
        self.assertTrue(dynamic["parametersRequired"])
        self.assertFalse(dynamic["runnable"])

    def test_given_back_returns_to_root_when_menu_is_replaced_then_replay_exposes_the_wrong_landing(self):
        case = next(row for row in self.plan["checks"] if row["kind"] == "sidebar-child-return")
        driver = Mock(spec=HarnessDriver)

        def page(route, role=None):
            names = {"menu": ("Menu", "Open menu"), "back": ("Back", "Go back")}
            rows = []
            if role:
                test_id, name = names[role]
                rows.append({"id": test_id, "name": name, "role": "button"})
            return {"route": route, "accessibility": rows}

        driver.observe_for_path.side_effect = [
            page("/", "menu"), page("/settings"), page("/settings/about"), page("/settings/about", "back"),
            page("/settings"), page("/settings", "back"), page("/settings", "back"), page("/"),
        ]
        result = verify_sidebar_child(driver, case, "http://127.0.0.1/reset")
        self.assertEqual(result["outcome"], "root-menu-replaced-by-back")
        self.assertEqual(result["rootBackLandedOn"], "/")
        self.assertFalse(result["passed"])
        self.assertEqual(driver.tap.call_args_list, [
            call("id", "^Menu$"), call("id", "^DrawerSettings$"), call("id", "^About$"),
            call("id", "^Back$"), call("id", "^Back$"),
        ])

    def test_given_contest_route_loads_late_when_checked_then_its_named_back_reopens_library_drawer(self):
        mapping = {
            "schema": "fuzzer-interaction-map/1",
            "routes": [{"route": "/", "dynamic": False}, {"route": "/contest", "dynamic": False}],
            "interactions": [action("DrawerHome", "sidebar-select", None, "/", entry="sidebar"),
                             action("Contest", "push", "/", "/contest")],
        }
        case = next(row for row in plan(mapping)["checks"] if row["kind"] == "sidebar-child-return")
        driver = Mock(spec=HarnessDriver)
        menu = {"id": "Menu", "name": "Open app menu", "role": "button"}
        back = {"name": "Back to Library", "role": "button"}
        driver.observe_for_path.side_effect = [
            {"route": "/", "accessibility": [menu]},
            {"route": "/", "accessibility": [menu]},
            {"route": "/contest", "accessibility": []},
            {"route": "/contest", "accessibility": [back]},
            {"route": "/", "accessibility": [menu]},
            {"route": "/", "accessibility": [menu]},
        ]
        result = verify_sidebar_child(driver, case, "http://127.0.0.1/reset")
        self.assertEqual(result["outcome"], "pass")
        self.assertEqual(driver.tap.call_args_list[-2:], [call("text", "^Back to Library$"), call("id", "^Menu$")])
