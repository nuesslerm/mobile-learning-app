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
# The harness double: an app of a few pages, where a tap shows what the page lists under the tapped control,
# a scroll shows what is below, and the address names the scenario the app says it is in.
HARNESS = '''#!{python}
import json, os, pathlib, re, sys
app = json.loads(pathlib.Path(os.environ["APP"]).read_text())
state = pathlib.Path(os.environ["APP"] + ".state")
verb, *rest = sys.argv[2:]
if verb == "open-link":
    with open(os.environ["APP"] + ".opened", "a") as opened:
        opened.write(" ".join(rest) + "\\n")
    path, _, scenario = re.sub("^[a-z]+://127.0.0.1:1(/visit-[^/]*/--)?", "", rest[0]).partition("scenario=")
    state.write_text(json.dumps([path.rstrip("?&"), scenario, []]))
    print('{{"ok": true}}')
    sys.exit()
path, scenario, taps = json.loads(state.read_text())
page = app.get(path, {{"route": "/", "shows": ["Home"]}})
page = {{**page, **page.get("under", {{}}).get(scenario, {{}})}}
if verb in ("tap-on", "scroll-until-visible"):
    taps.append("below" if verb == "scroll-until-visible" else re.sub(r"\\\\(.)", r"\\1", rest[1].strip("^$")))
    state.write_text(json.dumps([path, scenario, taps]))
    print('{{"ok": true}}')
elif verb == "take-screenshot":
    pathlib.Path(rest[0]).write_text(json.dumps([path, scenario, taps]))
    print('{{"ok": true}}')
elif verb == "hierarchy":
    shows = [*page["shows"], *(name for tap in taps for name in page.get("taps", {{}}).get(tap, []))]
    rows = [{{"id": name, "label": name, "visible": True, "enabled": True}} for name in shows]
    if "route" in page:
        rows.append({{"id": "fuzzer-fixture-route", "label": page["route"], "visible": True}})
        rows.append({{"id": "fuzzer-fixture-scenario", "label": page.get("scenario", scenario), "visible": True}})
    result = {{"dom": rows, "accessibility": []}}
    if "further" in page:
        below = 0 if "below" in taps else 900
        frame = lambda y, height: {{"x": 0, "y": y, "width": 400, "height": height}}
        result = [{{"type": "XCUIElementTypeApplication", "frame": frame(0, 800)}},
                  *({{**row, "frame": frame(below if row["id"] in page["further"] else 0, 40)}} for row in rows)]
    print(json.dumps({{"ok": True, "result": result}}))
'''


def listed(name: str, route: str, kind: str = "base", *, at: str | None = None, tap: tuple[str, ...] = (), landmarks: tuple[str, ...] = (),
           scenario: str = "ready") -> dict[str, Any]:
    return {"id": name, "name": f"{route} · {name}", "route": route, "state": {"kind": kind},
            "opening": {"scenario": scenario, "at": at or route, "tap": [{"strategy": "id", "value": control} for control in tap]},
            "landmarks": [{"strategy": "id", "value": value} for value in landmarks]}


class TargetTests(unittest.TestCase):
    def setUp(self) -> None:
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.harness = self.directory / "wf"
        self.harness.write_text(HARNESS.format(python=sys.executable))
        self.harness.chmod(self.harness.stat().st_mode | stat.S_IXUSR)

    def crawl(self, app: dict[str, Any], screens: list[dict[str, Any]], *, schema: str = "ui-screens/1",
              reset: str = "http://127.0.0.1:1/", platform: str = "browser") -> dict[str, Any]:
        for name, document in (("app", app), ("screens", {"schema": schema, "screens": screens}), ("catalog", {"fixtures": [{
                "id": "app", "reset": reset, "arriveMs": 400}]})):
            (self.directory / f"{name}.json").write_text(json.dumps(document), encoding="utf-8")
        ran = subprocess.run(
            [sys.executable, "-B", "-m", "ui", "--wf", str(self.harness), "crawl", "--targets", str(self.directory / "screens.json"),
             "--platform", platform, "--device", "double", "--catalog", str(self.directory / "catalog.json"), "--fixture", "app",
             "--build", "app/dark", "--store", str(self.directory / "store")],
            capture_output=True, text=True, timeout=60, check=False,
            env={**os.environ, "PYTHONPATH": str(CLIS), "APP": str(self.directory / "app.json")})
        return json.loads(ran.stdout)

    def test_given_screens_the_app_reaches_when_visited_then_each_is_captured_with_what_told_it_apart(self) -> None:
        # Given a list of a base view, a sheet one tap opens, an error under a scenario, and a note further down the page
        app = {
            "/problem/two-sum": {"route": "/problem/two-sum", "shows": ["Title", "Choose"],
                                 "taps": {"Choose": ["Sheet"], "below": ["Note"]}, "under": {"library.offline": {"shows": ["Retry"]}}},
        }
        here = "/problem/two-sum"
        screens = [listed("problem", "/problem/[id]", at=here, landmarks=("Title",)),
                   listed("sheet", "/problem/[id]", "overlay", at=here, tap=("Choose",), landmarks=("Sheet",)),
                   listed("error", "/problem/[id]", "error", at=here, scenario="library.offline"),
                   listed("note", "/problem/[id]", "empty", at=here, landmarks=("Note",))]

        # When the list is visited
        receipt = self.crawl(app, screens)

        # Then all are reached, in the order of the list, and nothing else was visited
        self.assertEqual(receipt["counts"], {"listed": 4, "reached": 4, "notReached": 0, "noFixture": 0})
        report = Path(receipt["report"])
        rows = json.loads(report.read_text())["screens"]
        self.assertEqual([(row["id"], row["toldBy"]) for row in rows], [
            ("problem", ["route", "scenario", "landmark"]), ("sheet", ["route", "scenario", "landmark"]),
            ("error", ["route", "scenario"]), ("note", ["route", "scenario", "landmark"])])

        # And the capture of the sheet was taken with the sheet open
        self.assertEqual(json.loads((report.parent / rows[1]["screenshot"]).read_text()), ["/problem/two-sum", "ready", ["Choose"]])
        self.assertIn("Sheet", [row["id"] for row in json.loads((report.parent / rows[1]["elements"]).read_text())["dom"]])

    def test_given_screens_the_app_does_not_reach_when_visited_then_each_says_why_and_the_rest_go_on(self) -> None:
        # Given screens that each miss something else, and a last one that is fine
        app = {"/settings": {"route": "/settings", "shows": ["Title", "Row"]}, "/plain": {"shows": ["Text"]},
               "/stuck": {"route": "/stuck", "shows": ["Text"], "scenario": "ready"}}
        screens = [
            listed("moved", "/gone"),
            {**listed("failure", "/settings", "error"), "opening": None, "noFixture": "No scenario provides it"},
            listed("sheet", "/settings", "overlay", tap=("Row",), landmarks=("Sheet",)),
            listed("same", "/settings", "selection", tap=("Row",)),
            listed("hidden", "/settings", "overlay", tap=("Menu",), landmarks=("Sheet",)),
            listed("unmarked", "/plain"),
            listed("stuck", "/stuck", "error", scenario="library.offline"),
            listed("settings", "/settings", landmarks=("Title",)),
            listed("idle", "/settings", "error", scenario="settings.offline"),
        ]

        # When the list is visited
        receipt = self.crawl(app, screens)

        # Then the reasons tell a wrong route, a missing scenario, a missing way, and a screen that did not change apart
        self.assertTrue(receipt["ok"])
        self.assertEqual(receipt["counts"], {"listed": 9, "reached": 1, "notReached": 7, "noFixture": 1})
        self.assertEqual({row["id"]: row["reason"] for row in receipt["notReached"]}, {
            "moved": "The app is on /, not on /gone",
            "failure": "No fixture: No scenario provides it",
            "sheet": "None of its elements is on the screen: Sheet",
            "same": "Its actions changed nothing on the screen",
            "hidden": "Menu, which leads here, is not on the screen",
            "unmarked": "Nothing on the screen tells this state apart",
            "stuck": "The app is in the scenario ready, not in library.offline",
            "idle": "Under settings.offline the screen looks exactly like settings",
        })

        # And a screen that was opened but is the wrong one still has its picture
        moved = json.loads(Path(receipt["report"]).read_text())["screens"][0]
        self.assertIn("screenshot", moved)

    def test_given_a_state_that_looks_like_an_earlier_one_when_visited_then_the_report_names_the_earlier_one(self) -> None:
        # Given two routes that show the same elements
        app = {"/old": {"route": "/old", "shows": ["Title"]}, "/new": {"route": "/new", "shows": ["Title"]}}

        # When both are visited
        receipt = self.crawl(app, [listed("old", "/old"), listed("new", "/new")])

        # Then the second says it is the same picture as the first
        rows = json.loads(Path(receipt["report"]).read_text())["screens"]
        self.assertEqual([row.get("sameAs") for row in rows], [None, "old"])

    def test_given_a_base_view_whose_landmark_is_further_down_when_visited_then_its_picture_is_the_top_of_the_page(self) -> None:
        # Given a page that says its route and scenario, with the listed element below the fold
        app = {"/long": {"route": "/long", "shows": ["Title"], "taps": {"below": ["Footer"]}}}

        # When its base view is visited
        receipt = self.crawl(app, [listed("long", "/long", landmarks=("Footer",))])

        # Then it is reached by its markers and captured before any scroll
        report = Path(receipt["report"])
        row = json.loads(report.read_text())["screens"][0]
        self.assertEqual(row["toldBy"], ["route", "scenario"])
        self.assertEqual(json.loads((report.parent / row["screenshot"]).read_text()), ["/long", "ready", []])

    def test_given_a_row_iphones_read_as_one_label_when_its_title_leads_on_then_the_row_is_tapped(self) -> None:
        # Given a row whose title and value are one element, beside a row whose title only starts the same
        app = {"/chat": {"route": "/chat", "shows": ["Font, System", "Font size, Large"], "taps": {"Font, System": ["Fonts"]}}}
        sheet = listed("fonts", "/chat", "overlay", landmarks=("Fonts",))
        sheet["opening"]["tap"] = [{"strategy": "text", "value": "Font"}]

        # When the sheet behind the title is visited
        receipt = self.crawl(app, [sheet])

        # Then the row was tapped and the sheet is open
        self.assertEqual(receipt["counts"]["reached"], 1)

    def test_given_an_iphone_that_lists_what_is_beyond_the_screen_when_it_leads_on_then_it_is_scrolled_to_first(self) -> None:
        # Given a page that lists a control and a card below the fold as visible, and a tap that works only after a scroll
        app = {"/runs": {"route": "/runs", "shows": ["Title", "Chain", "Card"], "further": ["Chain", "Card"], "taps": {"Chain": ["Steps"]}}}
        screens = [listed("steps", "/runs", "empty", tap=("Chain",), landmarks=("Steps",)),
                   listed("card", "/runs", "empty", landmarks=("Card",))]

        # When the state behind the control and the state of the card are visited
        receipt = self.crawl(app, screens, platform="ios")

        # Then both pictures were taken after the scroll
        self.assertEqual(receipt["counts"]["reached"], 2)
        report = Path(receipt["report"])
        self.assertEqual([json.loads((report.parent / row["screenshot"]).read_text())[2] for row in json.loads(report.read_text())["screens"]],
                         [["below", "Chain"], ["below"]])

    def test_given_a_native_app_when_screens_are_visited_then_each_opens_it_under_a_new_address(self) -> None:
        # Given the reset of an app on a phone, where a second link to the same address stacks a screen on the last one
        app = {"/old": {"route": "/old", "shows": ["Title"]}, "/new": {"route": "/new", "shows": ["Name"]}}

        # When two screens are visited
        receipt = self.crawl(app, [listed("old", "/old"), listed("new", "/new")], reset="exp://127.0.0.1:1/visit-{visit}/--")

        # Then both are reached, each under an address of its own
        self.assertEqual(receipt["counts"]["reached"], 2)
        opened = (self.directory / "app.json.opened").read_text().splitlines()
        self.assertEqual(len({link.split("/--")[0] for link in opened}), 2)

    def test_given_a_long_list_on_a_native_app_when_visited_then_the_app_is_restarted_now_and_then(self) -> None:
        # Given more screens than one run of the app has memory for, and the same list for a page
        app = {f"/row-{index}": {"route": f"/row-{index}", "shows": [f"Row {index}"]} for index in range(17)}
        screens = [listed(route.strip("/"), route) for route in app]

        # When they are visited in a native app and in a browser
        native = self.crawl(app, screens, reset="exp://127.0.0.1:1/visit-{visit}/--")
        log = self.directory / "app.json.opened"
        restarts = [place for place, link in enumerate(log.read_text().splitlines()) if "--relaunch" in link]
        log.unlink()
        self.crawl(app, screens)

        # Then the native app starts afresh at the first screen and after fifteen, and the page never does
        self.assertEqual(native["counts"]["reached"], 17)
        self.assertEqual(restarts, [0, 15])
        self.assertNotIn("--relaunch", log.read_text())

    def test_given_a_file_that_is_no_screen_list_when_visited_then_the_error_says_how_to_write_one(self) -> None:
        # Given the interaction map instead of the screen list
        # When it is given as the targets
        receipt = self.crawl({}, [], schema="fuzzer-interaction-map/1")

        # Then the call fails with the command that writes a list
        self.assertFalse(receipt["ok"])
        self.assertIn("`wf ui chart --out`", receipt["error"])


if __name__ == "__main__":
    unittest.main()
