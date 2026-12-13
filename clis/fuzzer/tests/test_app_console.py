import json
import unittest
from unittest.mock import patch

from fuzzer.app_console import FixtureConsole


class FakeBrowser:
    platform = "browser"
    lines = []

    def console_logs(self):
        return self.lines


class AppConsoleTest(unittest.TestCase):
    def test_given_pinned_browser_when_the_crawl_flushes_then_only_new_known_event_labels_are_sent(self):
        browser = FakeBrowser()
        env = {"BETTERSTACK_INGEST_HOST": "fixture.betterstackdata.com",
               "EXPO_PUBLIC_BETTERSTACK_TOKEN": "fixture-token"}
        fixture = {"id": "library", "reset": "http://127.0.0.1:8000/reset"}
        browser.lines = ["info: app.boot {context: 'earlier-run'}"]
        with patch.dict("os.environ", env, clear=True), patch("fuzzer.app_console._event_names",
                                                           return_value={"app.boot", "route.change"}):
            console = FixtureConsole.open(browser, fixture, "fuzz-run")
        browser.lines = [*browser.lines, "debug: route.change {token: 'do-not-forward'}",
                         "info: account.custom.unknown {secret: 'do-not-forward'}",
                         "info: app.boot {context: 'new-run'}"]
        with patch("fuzzer.app_console._post", return_value=True) as post:
            self.assertEqual(console.close(), {"appLogsSent": 2, "appLogsPending": 0})
        host, batch, token = post.call_args.args
        self.assertEqual((host, token), ("https://fixture.betterstackdata.com", "fixture-token"))
        self.assertEqual([row["message"] for row in batch], ["route.change", "app.boot"])
        self.assertTrue(all(row["runId"] == "fuzz-run" and row["fixture"] == "library" for row in batch))
        self.assertNotIn("do-not-forward", json.dumps(batch))
        self.assertNotIn("earlier-run", json.dumps(batch))

    def test_given_a_non_fixture_url_when_opening_then_browser_console_export_stays_off(self):
        self.assertIsNone(FixtureConsole.open(
            FakeBrowser(), {"id": "remote", "reset": "https://example.test/"}, "fuzz-run"))

    def test_given_an_ingest_failure_when_the_crawl_finishes_then_unsent_events_are_retried(self):
        browser = FakeBrowser()
        with patch("fuzzer.app_console.monotonic", side_effect=[0, 31, 32]):
            console = FixtureConsole(browser, "library", "fuzz-run",
                                     "https://fixture.betterstackdata.com", "fixture-token", {"app.boot"})
            browser.lines = ["info: app.boot {}"]
            with patch("fuzzer.app_console._post", side_effect=[False, True]) as post:
                console.capture()
                self.assertEqual(console.close(), {"appLogsSent": 1, "appLogsPending": 0})
        self.assertEqual(post.call_count, 2)
        self.assertEqual(post.call_args_list[0], post.call_args_list[1])
