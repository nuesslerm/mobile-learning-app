import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from typing import Any
import unittest


REPO = Path(__file__).resolve().parents[3]
TYPESCRIPT = REPO / "frontend/mla-tamagui/node_modules/typescript"
LIBRARY = """
    import { useState } from 'react';
    export default function Library({ problems, loadError }) {
      const [choosing, setChoosing] = useState(false);
      return <View>
        {loadError ? <Notice testID="LibraryError" /> : null}
        {loadError && problems ? <Notice testID="LibraryStaleError" /> : null}
        {problems.length === 0 ? <Text testID="LibraryEmpty" /> : null}
        <Pressable testID="LibraryChoose" onPress={() => setChoosing(true)} />
        <Pressable testID="LibraryChooseToo" onPress={() => setChoosing(true)} />
        <Sheet open={choosing} testID="LibrarySheet" />
      </View>;
    }
"""


@unittest.skipUnless(shutil.which("node") and TYPESCRIPT.is_dir(), "Needs the workspace TypeScript compiler")
class ScreenListTests(unittest.TestCase):
    def setUp(self) -> None:
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.workspace = Path(temp.name)
        self.write("package.json", "{}")
        self.write("tsconfig.json", '{"compilerOptions":{"jsx":"preserve","moduleResolution":"bundler","module":"esnext","types":[]}}')
        self.write("app/index.tsx", 'export { default } from "../Library";')
        self.write("app/shared.tsx", 'export { default } from "../Library";')
        self.write("app/old.tsx", "export default function Old() { return <Redirect href=\"/\" />; }")
        self.write("Library.tsx", LIBRARY)
        modules = self.workspace / "app/node_modules"
        modules.mkdir()
        (modules / "typescript").symlink_to(TYPESCRIPT.resolve(), target_is_directory=True)
        self.excluded = [{"route": "/old", "reason": "Only redirects"}]

    def write(self, filename: str, content: str) -> None:
        path = self.workspace / "app" / filename
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    def chart(self, *flags: str) -> dict[str, Any]:
        exclude = self.workspace / "excluded.json"
        exclude.write_text(json.dumps(self.excluded), encoding="utf-8")
        ran = subprocess.run(
            [sys.executable, "-B", "-m", "ui", "--wf", "wf-not-called", "chart", "--root", str(self.workspace), "--app", "app",
             "--exclude", str(exclude), *flags],
            capture_output=True, text=True, timeout=60, check=False, env={**os.environ, "PYTHONPATH": str(REPO / "clis")})
        return json.loads(ran.stdout)

    def test_given_a_screen_shown_on_two_routes_when_listed_then_each_state_counts_once_and_the_most_led_to_comes_first(self) -> None:
        # Given one screen on two routes, with a sheet two controls open, two error notices, and an empty text
        # When the source is charted
        listed = self.chart()

        # Then the base views come first, and each state follows once, the sheet before those no action leads to
        self.assertEqual([(row["rank"], row["route"], row["state"]["kind"]) for row in listed["screens"]], [
            (1, "/", "base"), (2, "/shared", "base"), (3, "/", "overlay"), (4, "/", "empty"), (5, "/", "error")])
        sheet = listed["screens"][2]
        self.assertEqual((sheet["actions"], sheet["alsoOn"]), (2, ["/shared"]))

        # And the sheet has its way there from the route's own URL, while the data states have none
        self.assertEqual([step["selector"]["value"] for step in sheet["path"]], ["LibraryChoose"])
        self.assertEqual([row["path"] for row in listed["screens"][3:]], [None, None])

        # And each names the elements that tell it apart on its route
        self.assertEqual([[mark["value"] for mark in row["landmarks"]] for row in listed["screens"] if row["route"] == "/"], [
            ["LibraryChoose", "LibraryChooseToo"], ["LibrarySheet"], ["LibraryEmpty"], ["LibraryError", "LibraryStaleError"]])

    def test_given_lines_moved_in_the_source_when_listed_again_then_the_list_has_the_same_bytes(self) -> None:
        # Given a list written from the source
        first, second = self.workspace / "first.json", self.workspace / "second.json"
        self.chart("--out", str(first))

        # When the screen's code moves down without changing, and the list is written again
        self.write("Library.tsx", "\n\n// a new line above\n" + LIBRARY)
        receipt = self.chart("--out", str(second))

        # Then the bytes are the same, and the receipt says what the file holds
        self.assertEqual(first.read_bytes(), second.read_bytes())
        self.assertEqual(receipt["counts"], {"base": 2, "states": 3, "listed": 5, "noFixture": 2})

    def test_given_an_exclude_list_when_listed_then_what_it_names_is_absent_with_its_reason(self) -> None:
        # Given a route left out, and the limit of one state beside the base views
        # When the source is charted
        listed = self.chart("--states", "1")

        # Then the route is not a screen but its reason is in the list, and only the first state is listed
        self.assertNotIn("/old", [row["route"] for row in listed["screens"]])
        self.assertEqual(listed["excluded"], self.excluded)
        self.assertEqual(listed["counts"], {"base": 2, "states": 3, "listed": 3, "noFixture": 0})

        # And an entry for something the app no longer has is an error that names it
        self.excluded.append({"route": "/gone", "reason": "Was a prototype"})
        self.assertEqual(self.chart()["error"], "Excluded, but not in the app: /gone")

    def test_given_scenarios_that_provide_states_when_listed_then_each_screen_says_how_to_open_it_or_why_nothing_can(self) -> None:
        # Given a route with a parameter, and a feature whose scenarios name its address and two of the library's states
        self.write("app/book/[id].tsx", "export default function Book() { return <Text testID=\"Book\" />; }")
        self.write("features/library/testing/scenarios.ts", """
            const atShelf = { at: '/?shelf=2' };
            export const libraryScenarios = featureScenarios(LIBRARY, {
              ready: { ports: () => ready(), states: { '/book/[id] · base': { at: '/book/42' } } },
              offline: { ports: () => offline(), states: {
                '/ · error · Library': { ...atShelf, tap: ['LibraryRetry', { text: 'Show why' }] },
              } },
            });
        """)

        # When the source is charted
        screens = {row["name"]: row for row in self.chart()["screens"]}

        # Then a claimed state opens under its scenario, and any other from its route with the actions that lead there
        self.assertEqual(screens["/ · error · Library"]["opening"], {"scenario": "library.offline", "at": "/?shelf=2", "tap": [
            {"strategy": "id", "value": "LibraryRetry"}, {"strategy": "text", "value": "Show why"}]})
        self.assertEqual(screens["/book/[id] · base"]["opening"], {"scenario": "ready", "at": "/book/42", "tap": []})
        self.assertEqual(screens["/ · Sheet open · Library"]["opening"],
                         {"scenario": "ready", "at": "/", "tap": [{"strategy": "id", "value": "LibraryChoose"}]})

        # And a state nothing brings up says so
        self.assertEqual((screens["/ · empty · Library"]["opening"], screens["/ · empty · Library"]["noFixture"]),
                         (None, "No action leads here, and no scenario provides it"))

    def test_given_screens_that_lead_to_each_other_when_listed_then_each_link_names_what_to_press_or_the_scenario(self) -> None:
        # Given a library that opens a book, a book that goes back, and scenarios for an error and for a sheet behind a tap
        self.write("Library.tsx", LIBRARY.replace("return <View>", "return <View><Pressable testID=\"OpenBook\" onPress={() => router.push(`/book/${problems[0]}`)} />")
                   .replace("import { useState }", "import { router } from 'expo-router'; import { useState }"))
        self.write("app/book/[id].tsx", """
            import { router } from 'expo-router';
            export default function Book() { return <Header testID="BookHeader" onBack={() => router.replace('/')} />; }
        """)
        self.write("features/library/testing/scenarios.ts", """
            export const libraryScenarios = featureScenarios(LIBRARY, {
              ready: { ports: ready, states: { '/book/[id] · base': { at: '/book/42' } } },
              offline: { ports: offline, states: { '/ · error · Library': {} } },
            });
        """)

        # When the source is charted
        listed = self.chart()

        # Then the links go from screen to screen, each with its element and its handler, or with the scenario that stands in for them
        names = {row["id"]: row["name"] for row in listed["screens"]}
        links = {(names[link["from"]], names[link["to"]]): link for link in listed["links"]}
        told = {way: (link["label"], link["selector"] and link["selector"]["value"], link["event"]) for way, link in links.items()
                if "/shared" not in way[0]}
        self.assertEqual(told, {
            ("/ · base", "/book/[id] · base"): ("OpenBook", "OpenBook", "onPress"),
            ("/book/[id] · base", "/ · base"): ("BookHeader", "BookHeader", "onBack"),
            ("/ · base", "/ · Sheet open · Library"): ("LibraryChoose", "LibraryChoose", "onPress"),
            ("/ · base", "/ · error · Library"): ("library.offline", None, None),
        })

    def test_given_a_scenario_for_a_state_the_app_does_not_have_when_listed_then_the_error_names_both(self) -> None:
        # Given a scenario that outlived the state it provides
        self.write("features/library/testing/scenarios.ts", """
            export const libraryScenarios = featureScenarios(LIBRARY, {
              ready: { ports: ready, states: {} },
              full: { ports: ready, states: { '/ · full · Library': {} } },
            });
        """)

        # When the source is charted
        receipt = self.chart()

        # Then it fails with the state and the scenario
        self.assertEqual((receipt["ok"], receipt["error"]), (False, "Scenarios provide states that the app does not have: / · full · Library (library.full)"))


if __name__ == "__main__":
    unittest.main()
