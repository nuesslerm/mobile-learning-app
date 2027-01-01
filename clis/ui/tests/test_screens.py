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
        self.assertEqual(receipt["counts"], {"base": 2, "states": 3, "listed": 5})

    def test_given_an_exclude_list_when_listed_then_what_it_names_is_absent_with_its_reason(self) -> None:
        # Given a route left out, and the limit of one state beside the base views
        # When the source is charted
        listed = self.chart("--states", "1")

        # Then the route is not a screen but its reason is in the list, and only the first state is listed
        self.assertNotIn("/old", [row["route"] for row in listed["screens"]])
        self.assertEqual(listed["excluded"], self.excluded)
        self.assertEqual(listed["counts"], {"base": 2, "states": 3, "listed": 3})

        # And an entry for something the app no longer has is an error that names it
        self.excluded.append({"route": "/gone", "reason": "Was a prototype"})
        self.assertEqual(self.chart()["error"], "Excluded, but not in the app: /gone")


if __name__ == "__main__":
    unittest.main()
