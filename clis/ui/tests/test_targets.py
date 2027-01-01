import json
import os
from pathlib import Path
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
from typing import Any
import unittest


CLIS = Path(__file__).resolve().parents[2]
# The harness double: an app of a few pages, where a tap shows what the page lists under the tapped control.
HARNESS = '''#!{python}
import json, os, pathlib, sys
app = json.loads(pathlib.Path(os.environ["APP"]).read_text())
state = pathlib.Path(os.environ["APP"] + ".state")
verb, *rest = sys.argv[2:]
if verb == "open-link":
    state.write_text(json.dumps([rest[0].removeprefix("http://127.0.0.1:1"), []]))
    print('{{"ok": true}}')
    sys.exit()
path, taps = json.loads(state.read_text())
page = app.get(path, {{"route": "/", "shows": ["Home"]}})
if verb == "tap-on":
    taps.append(rest[1].strip("^$"))
    state.write_text(json.dumps([path, taps]))
    print('{{"ok": true}}')
elif verb == "take-screenshot":
    pathlib.Path(rest[0]).write_text(json.dumps([path, taps]))
    print('{{"ok": true}}')
elif verb == "hierarchy":
    shows = [*page["shows"], *(name for tap in taps for name in page.get("taps", {{}}).get(tap, []))]
    rows = [{{"id": name, "visible": True, "enabled": True}} for name in shows]
    if "route" in page:
        rows.append({{"id": "fuzzer-fixture-route", "label": page["route"], "visible": True}})
    print(json.dumps({{"ok": True, "result": {{"dom": rows, "accessibility": []}}}}))
'''


def listed(name: str, route: str, kind: str = "base", *, path: list[str] | None, landmarks: tuple[str, ...] = (),
           event: str = "onPress") -> dict[str, Any]:
    steps = None if path is None else [
        {"action": control, "component": "Screen", "event": event, "selector": {"strategy": "id", "value": control}} for control in path]
    return {"id": name, "name": f"{route} · {name}", "route": route, "state": {"kind": kind}, "path": steps,
            "landmarks": [{"strategy": "id", "value": value} for value in landmarks]}


class TargetTests(unittest.TestCase):
    def setUp(self) -> None:
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.harness = self.directory / "wf"
        self.harness.write_text(HARNESS.format(python=sys.executable))
        self.harness.chmod(self.harness.stat().st_mode | stat.S_IXUSR)

    def crawl(self, app: dict[str, Any], screens: list[dict[str, Any]], *, schema: str = "ui-screens/1") -> dict[str, Any]:
        for name, document in (("app", app), ("screens", {"schema": schema, "screens": screens}), ("catalog", {"fixtures": [{
                "id": "app", "reset": "http://127.0.0.1:1/", "arriveMs": 400, "paths": {"/problem/[id]": "/problem/two-sum"}}]})):
            (self.directory / f"{name}.json").write_text(json.dumps(document), encoding="utf-8")
        ran = subprocess.run(
            [sys.executable, "-B", "-m", "ui", "--wf", str(self.harness), "crawl", "--targets", str(self.directory / "screens.json"),
             "--platform", "browser", "--device", "double", "--catalog", str(self.directory / "catalog.json"), "--fixture", "app",
             "--build", "app/dark", "--store", str(self.directory / "store")],
            capture_output=True, text=True, timeout=60, check=False,
            env={**os.environ, "PYTHONPATH": str(CLIS), "APP": str(self.directory / "app.json")})
        return json.loads(ran.stdout)

    def test_given_screens_the_app_reaches_when_visited_then_each_is_captured_with_what_told_it_apart(self) -> None:
        # Given a list of a base view, a screen with a sample path, and a sheet one tap opens
        app = {
            "/problem/two-sum": {"route": "/problem/two-sum", "shows": ["Title", "Choose"], "taps": {"Choose": ["Sheet"]}},
        }
        screens = [listed("problem", "/problem/[id]", path=[], landmarks=("Title",)),
                   listed("sheet", "/problem/[id]", "overlay", path=["Choose"], landmarks=("Sheet",))]

        # When the list is visited
        receipt = self.crawl(app, screens)

        # Then both are reached, in the order of the list, and nothing else was visited
        self.assertEqual(receipt["counts"], {"listed": 2, "reached": 2, "notReached": 0})
        report = Path(receipt["report"])
        rows = json.loads(report.read_text())["screens"]
        self.assertEqual([(row["id"], row["toldBy"]) for row in rows], [("problem", ["route", "landmark"]), ("sheet", ["route", "landmark"])])

        # And the capture of the sheet was taken with the sheet open
        self.assertEqual(json.loads((report.parent / rows[1]["screenshot"]).read_text()), ["/problem/two-sum", ["Choose"]])
        self.assertIn("Sheet", [row["id"] for row in json.loads((report.parent / rows[1]["elements"]).read_text())["dom"]])

    def test_given_screens_the_app_does_not_reach_when_visited_then_each_says_why_and_the_rest_go_on(self) -> None:
        # Given screens that each miss something else, and a last one that is fine
        app = {"/settings": {"route": "/settings", "shows": ["Title", "Row"]}, "/plain": {"shows": ["Text"]}}
        screens = [
            listed("moved", "/gone", path=[]),
            listed("no-sample", "/user/[id]", path=[]),
            listed("failure", "/settings", "error", path=None, landmarks=("Retry",)),
            listed("sheet", "/settings", "overlay", path=["Row"], landmarks=("Sheet",)),
            listed("same", "/settings", "selection", path=["Row"]),
            listed("hidden", "/settings", "overlay", path=["Menu"], landmarks=("Sheet",)),
            listed("typed", "/settings", "selection", path=["Row"], event="onChange"),
            listed("unmarked", "/plain", path=[]),
            listed("settings", "/settings", path=[], landmarks=("Title",)),
        ]

        # When the list is visited
        receipt = self.crawl(app, screens)

        # Then the reasons tell a wrong route, a missing sample, a missing way, and a screen that did not change apart
        self.assertTrue(receipt["ok"])
        self.assertEqual(receipt["counts"], {"listed": 9, "reached": 1, "notReached": 8})
        self.assertEqual({row["id"]: row["reason"] for row in receipt["notReached"]}, {
            "moved": "The app is on /, not on /gone",
            "no-sample": "The fixture's paths have no entry for /user/[id]",
            "failure": "No action leads here, and no scenario provides it",
            "sheet": "None of its elements is on the screen: Sheet",
            "same": "Its actions changed nothing on the screen",
            "hidden": "Menu, which leads here, is not on the screen",
            "typed": "Row needs onChange, which a tap does not do",
            "unmarked": "Nothing on the screen tells this state apart",
        })

        # And a screen that was opened but is the wrong one still has its picture
        moved = json.loads(Path(receipt["report"]).read_text())["screens"][0]
        self.assertIn("screenshot", moved)

    def test_given_a_state_that_looks_like_an_earlier_one_when_visited_then_the_report_names_the_earlier_one(self) -> None:
        # Given two routes that show the same elements
        app = {"/old": {"route": "/old", "shows": ["Title"]}, "/new": {"route": "/new", "shows": ["Title"]}}

        # When both are visited
        receipt = self.crawl(app, [listed("old", "/old", path=[]), listed("new", "/new", path=[])])

        # Then the second says it is the same picture as the first
        rows = json.loads(Path(receipt["report"]).read_text())["screens"]
        self.assertEqual([row.get("sameAs") for row in rows], [None, "old"])

    def test_given_a_file_that_is_no_screen_list_when_visited_then_the_error_says_how_to_write_one(self) -> None:
        # Given the interaction map instead of the screen list
        # When it is given as the targets
        receipt = self.crawl({}, [], schema="fuzzer-interaction-map/1")

        # Then the call fails with the command that writes a list
        self.assertFalse(receipt["ok"])
        self.assertIn("`wf ui chart --out`", receipt["error"])


if __name__ == "__main__":
    unittest.main()
