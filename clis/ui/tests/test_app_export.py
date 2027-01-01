import json
import os
from pathlib import Path
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
from typing import Any
import unittest
from urllib.request import urlopen

CLIS = Path(__file__).resolve().parents[2]
# The Expo double: an export that says which build it was asked for, and the app config.
EXPO = '''#!{python}
import json, os, pathlib, sys
words = sys.argv[1:]
if words[0] == "config":
    print(json.dumps({{"slug": "app", "sdkVersion": "58.0.0", "userInterfaceStyle": "automatic"}}))
    sys.exit()
if os.environ["EXPO_PUBLIC_SKIN"] == "rn":
    sys.exit("Metro could not resolve a module")
out = pathlib.Path(words[words.index("--output-dir") + 1])
out.mkdir(parents=True)
(out / "index-abc.js").write_text(json.dumps([words, {{key: value for key, value in os.environ.items() if key.startswith("EXPO_PUBLIC_")}}]))
(out / "font").write_text("letters")
(out / "page.html").write_text("a page of the app")
assets = [{{"path": "font", "ext": "ttf"}}, {{"path": "page.html", "ext": "html"}}]
(out / "metadata.json").write_text(json.dumps({{"fileMetadata": {{words[words.index("--platform") + 1]: {{"bundle": "index-abc.js", "assets": assets}}}}}}))
'''


class AppExportTests(unittest.TestCase):
    def setUp(self) -> None:
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        expo = self.directory / "frontend/mla-tamagui/node_modules/.bin/expo"
        expo.parent.mkdir(parents=True)
        expo.write_text(EXPO.format(python=sys.executable))
        expo.chmod(expo.stat().st_mode | stat.S_IXUSR)

    def command(self, *words: str) -> tuple[list[str], dict[str, Any]]:
        return ([sys.executable, "-B", "-m", "ui", "--wf", "wf-not-called", "crawl", "fixture", *words],
                {"cwd": self.directory, "text": True, "env": {**os.environ, "PYTHONPATH": str(CLIS)}})

    def build(self, skin: str, platform: str) -> dict[str, Any]:
        words, options = self.command("build", "--skin", skin, "--platform", platform, "--out", str(self.directory / skin))
        return json.loads(subprocess.run(words, **options, capture_output=True, timeout=60, check=False).stdout)

    def test_given_an_ios_build_of_a_skin_when_a_phone_opens_any_visit_then_it_gets_that_build_as_an_update(self) -> None:
        # Given the app built for a skin on its scenarios
        self.assertTrue(self.build("orca", "ios")["ok"])

        # When the build is served
        words, options = self.command("serve", "--export", str(self.directory / "orca"), "--out", str(self.directory / "site"))
        with subprocess.Popen(words, **options, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as server:
            self.addCleanup(server.kill)
            assert server.stdout
            served = json.loads(server.stdout.readline())
            [fixture] = json.loads(Path(served["catalog"]).read_text())["fixtures"]
            with urlopen(f"{served['base']}/visit-1", timeout=5) as answer:
                update, kind = json.load(answer), answer.headers["content-type"]
            with urlopen(update["launchAsset"]["url"], timeout=5) as bundle:
                asked, public = json.load(bundle)
            server.kill()

        # Then the update is the one Expo Go 58 takes, under the app's own config
        self.assertEqual(kind, "application/expo+json")
        self.assertEqual(update["runtimeVersion"], "exposdk:58.0.0")
        self.assertEqual(update["extra"]["expoClient"]["userInterfaceStyle"], "automatic")
        self.assertEqual([asset["contentType"] for asset in update["assets"]], ["font/ttf", "text/html"])
        # And the phone keeps a page under the name the app opens it by
        self.assertEqual([asset["key"] + asset["fileExtension"] for asset in update["assets"]], ["font.ttf", "page.html"])

        # And its bundle is this skin's alone, on scenarios, in a form Expo Go reads
        self.assertEqual(public, {"EXPO_PUBLIC_SCENARIOS": "1", "EXPO_PUBLIC_SKIN": "orca", "EXPO_PUBLIC_SINGLE_SKIN": "1"})
        self.assertIn("--no-bytecode", asked)
        self.assertTrue(fixture["reset"].startswith("exp://127.0.0.1:"))

    def test_given_a_build_that_fails_when_asked_for_then_the_error_says_what_expo_said(self) -> None:
        receipt = self.build("rn", "browser")

        self.assertFalse(receipt["ok"])
        self.assertIn("Metro could not resolve a module", receipt["error"])


if __name__ == "__main__":
    unittest.main()
