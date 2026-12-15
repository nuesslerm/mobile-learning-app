from base64 import b64decode
from contextlib import closing, nullcontext
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sqlite3
import tarfile
from tempfile import TemporaryDirectory
from threading import Event
import unittest
from unittest.mock import patch

from fuzzer.infrastructure import crawl
from fuzzer.infrastructure import image_archive
from fuzzer.infrastructure.dataset import Dataset, path_metrics


def write_screenshot_archive(path, screenshots):
    entries = []
    with tarfile.open(path, "w") as archive:
        def append(name, content):
            member = tarfile.TarInfo(name)
            member.size = len(content)
            archive.addfile(member, BytesIO(content))

        for source, png_digest, image in screenshots:
            digest = sha256(image).hexdigest()
            member = f"images/{digest}.webp"
            if not any(row["member"] == member for row in entries):
                append(member, image)
            entries.append({"source": source, "sourceSha256": png_digest, "member": member,
                            "sha256": digest, "width": 1, "height": 1})
        append("manifest.json", json.dumps({"schema": image_archive.SCHEMA, "images": entries}).encode())


class DatasetTest(unittest.TestCase):
    def test_given_two_screenshots_when_encoded_together_then_archive_order_and_deduplication_are_preserved(self):
        png = b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg==")
        webp = b64decode("UklGRhwAAABXRUJQVlA4TA8AAAAvAAAAAAcQ/Y/+ByKi/wEA")
        first = f"crawl-screenshots/{'a' * 64}/{'b' * 64}.png"
        second = f"crawl-screenshots/{'a' * 64}/{'c' * 64}.png"
        second_started = Event()
        overlapped = []

        def encode_capture(source, destination):
            if source.name == Path(first).name:
                overlapped.append(second_started.wait(5))
            else:
                second_started.set()
            return webp

        with TemporaryDirectory() as working:
            root = Path(working)
            (root / first).parent.mkdir(parents=True)
            (root / first).write_bytes(png)
            (root / second).write_bytes(png)
            with patch.object(image_archive, "_compress", side_effect=encode_capture):
                archive = image_archive.create([root], root / "screenshots.tar")

        self.assertEqual(overlapped, [True])
        self.assertEqual([entry["source"] for entry in archive["images"]], [first, second])
        self.assertEqual({entry["member"] for entry in archive["images"]}, {f"images/{sha256(webp).hexdigest()}.webp"})

    def test_given_a_detached_branch_when_ranked_then_the_first_missing_edge_counts_its_pending_actions(self):
        root_path = [{"screen": "root", "target": "open", "nextScreen": "ready"}]
        missing = {"screen": "ready", "target": "configure", "nextScreen": "historical"}
        alternate = {**missing, "target": "other"}
        descendant = {"screen": "historical", "target": "next", "nextScreen": "child"}
        graph = {
            "start": "root",
            "screens": {
                "root": {"open": {"ready": {"route": root_path}}},
                "ready": {"configure": {"current": {}}},
                "current": {},
                "historical": {"tap": {}, "covered": {}, "next": {"child": {"route": [*root_path, missing, descendant]}}},
                "child": {"tap": {}},
                "unknown": {"tap": {}},
            },
            "actions": {"configure": {"verb": "tap-on", "selector": "Configure"},
                        "other": {"verb": "tap-on", "selector": "Other"}},
            "deferred": {"historical": ["covered"]},
            "replayDrift": [{"priorOutcomes": {"historical": {"route": [*root_path, missing]}}},
                            {"priorOutcomes": {"historical": {"route": [*root_path, alternate]}}}],
        }
        with TemporaryDirectory() as working:
            dataset = Dataset("wf", Path(working) / "crawl.sqlite")
            with patch.object(dataset, "graph", return_value=graph):
                report = dataset.detached("crawl", limit=1)

        self.assertEqual(report["detachedPendingActions"], 3)
        self.assertEqual(report["attributedPendingActions"], 2)
        self.assertEqual(report["candidateCount"], 2)
        candidate, = report["candidates"]
        self.assertEqual(candidate["pendingActions"], 2)
        self.assertEqual(candidate["dependentScreens"], 2)
        self.assertEqual(candidate["shortestWitness"], [*root_path, missing])
        self.assertIn("current", graph["screens"]["ready"]["configure"])

    def test_given_a_missing_edge_between_reachable_screens_when_ranked_then_new_coverage_comes_first(self):
        shortcut = {"screen": "root", "target": "shortcut", "nextScreen": "ready"}
        older = {"screen": "ready", "target": "older", "nextScreen": "distant"}
        direct = {"screen": "root", "target": "direct", "nextScreen": "near"}
        graph = {
            "start": "root",
            "screens": {
                "root": {"open": {"ready": {}}},
                "ready": {},
                "distant": {"one": {}, "two": {}, "three": {}},
                "near": {"tap": {}, "covered": {}, "next": {"child": {}}},
                "child": {"tap": {}},
            },
            "actions": {"shortcut": {"verb": "tap-on"}, "direct": {"verb": "tap-on"}},
            "deferred": {"near": ["covered"]},
            "replayDrift": [
                {"priorOutcomes": {"distant": {"route": [shortcut, older]}}},
                {"priorOutcomes": {"near": {"route": [direct]}}},
            ],
        }
        with TemporaryDirectory() as working:
            dataset = Dataset("wf", Path(working) / "crawl.sqlite")
            with patch.object(dataset, "graph", return_value=graph):
                direct_candidate, historical_candidate = dataset.detached("crawl", limit=2)["candidates"]

        self.assertEqual(direct_candidate["shortestWitness"], [direct])
        self.assertEqual(direct_candidate["immediatelyReachableActions"], 2)
        self.assertEqual(historical_candidate["shortestWitness"], [shortcut])
        self.assertEqual(historical_candidate["pendingActions"], 3)
        self.assertEqual(historical_candidate["immediatelyReachableActions"], 0)

    def test_given_published_crawl_and_replay_runs_when_importing_recordings_then_saved_graphs_are_not_replaced(self):
        graph = {"schema": crawl.SCHEMA, "fixture": "settings", "platform": "browser",
                 "build": "original", "start": "root"}
        scope = {"fixture": graph["fixture"], "platform": graph["platform"], "build": graph["build"],
                 "expectedRoot": graph["start"], "observedRoot": graph["start"]}
        with TemporaryDirectory() as working:
            directory = Path(working)
            stores = []
            for name in ("recorded", "replay", "unrelated"):
                store = directory / name
                stores.append(store)
                path = crawl.graph_path(store, {"id": graph["fixture"]}, graph["platform"], graph["build"])
                path.parent.mkdir(parents=True)
                path.write_text(json.dumps(graph))
                (store / "video").mkdir()
                (store / "video/run.mp4").write_bytes(b"recording")
                (store / "bundle.json").write_text(json.dumps({
                    "runId": f"run-{name}", "recordings": ["video/run.mp4"], "report": {"json": "report.json"},
                }))
                report = {**scope, "verdict": "pass", "durationS": 2}
                if name == "replay":
                    report["replay"] = {"screen": "settings", "replayedSteps": 1}
                else:
                    report["crawl"] = {"graph": str(path)}
                if name == "unrelated":
                    report["fixture"] = "dashboard"
                (store / "report.json").write_text(json.dumps(report))

            dataset = Dataset("wf", directory / "crawl.sqlite")
            with patch.object(dataset, "send", return_value=[{}]) as send:
                imported = dataset.import_stores(stores, runs_only=True)

            self.assertEqual(imported, {"graphs": 3, "imported": 0, "runReceipts": 2})
            saved = [call.args[0][0] for call in send.call_args_list]
            self.assertEqual([item["operation"] for item in saved], ["run", "run"])
            self.assertEqual([item["run"]["kind"] for item in saved], ["crawl", "replay"])
            self.assertEqual([item["run"]["recordings"] for item in saved], [
                [{"file": "video/run.mp4", "bundle": "run-recorded"}],
                [{"file": "video/run.mp4", "bundle": "run-replay"}],
            ])
            self.assertEqual(json.loads(saved[1]["run"]["report"]), {"screen": "settings", "replayedSteps": 1})

    def test_given_superseded_screenshots_when_compacted_then_only_indexed_captures_are_kept(self):
        red = b64decode("UklGRhwAAABXRUJQVlA4TA8AAAAvAAAAAAcQ/Y/+ByKi/wEA")
        blue = b64decode("UklGRhwAAABXRUJQVlA4TBAAAAAvAAAAAAdQwOh//wMR0f8A")
        primary = f"crawl-screenshots/{'a' * 64}/{'b' * 64}.png"
        variant = f"crawl-screenshots/{'c' * 64}/{'b' * 64}.png"
        extra = f"crawl-screenshots/{'a' * 64}/{'d' * 64}.png"
        discarded = f"crawl-screenshots/{'a' * 64}/{'e' * 64}.png"
        with TemporaryDirectory() as working:
            directory = Path(working)
            old, new, output = (directory / name for name in ("old.tar", "new.tar", "output.tar"))
            write_screenshot_archive(old, [(primary, "1" * 64, red), (variant, "1" * 64, red),
                                           (discarded, "1" * 64, red)])
            write_screenshot_archive(new, [(primary, "2" * 64, blue), (extra, "2" * 64, blue)])
            database = directory / "crawl.sqlite"
            with closing(sqlite3.connect(database)) as connection, connection:
                connection.execute("CREATE TABLE snapshots(screenshot, screenshot_sha256)")
                connection.execute("CREATE TABLE transitions(before_screenshot, after_screenshot)")
                connection.executemany("INSERT INTO snapshots VALUES (?, ?)",
                                       [(primary, "2" * 64), (variant, "1" * 64)])
                connection.execute("INSERT INTO transitions VALUES (?, ?)", (primary, extra))

            receipt = Dataset("wf", database).compact_archive([old, new], output)

            self.assertEqual(receipt["uniqueImages"], 2)
            manifest = image_archive.verify(output)["images"]
            self.assertEqual({row["source"]: row["sourceSha256"] for row in manifest},
                             {primary: "2" * 64, extra: "2" * 64, variant: "1" * 64})

    def test_given_two_indexed_versions_of_one_source_when_compacted_then_both_hashes_are_preserved(self):
        red = b64decode("UklGRhwAAABXRUJQVlA4TA8AAAAvAAAAAAcQ/Y/+ByKi/wEA")
        blue = b64decode("UklGRhwAAABXRUJQVlA4TBAAAAAvAAAAAAdQwOh//wMR0f8A")
        source = f"crawl-screenshots/{'a' * 64}/{'b' * 64}.png"
        with TemporaryDirectory() as working:
            directory = Path(working)
            old, new, output = (directory / name for name in ("old.tar", "new.tar", "output.tar"))
            write_screenshot_archive(old, [(source, "1" * 64, red)])
            write_screenshot_archive(new, [(source, "2" * 64, blue)])
            database = directory / "crawl.sqlite"
            with closing(sqlite3.connect(database)) as connection, connection:
                connection.execute("CREATE TABLE snapshots(screenshot, screenshot_sha256)")
                connection.execute("CREATE TABLE transitions(before_screenshot, after_screenshot)")
                connection.executemany("INSERT INTO snapshots VALUES (?, ?)",
                                       [(source, "1" * 64), (source, "2" * 64)])

            receipt = Dataset("wf", database).compact_archive([old, new], output)

            self.assertEqual(receipt["uniqueImages"], 2)
            manifest = image_archive.verify(output)
            self.assertEqual({(row["source"], row["sourceSha256"], row["sha256"]) for row in manifest["images"]},
                             {(source, "1" * 64, sha256(red).hexdigest()),
                              (source, "2" * 64, sha256(blue).hexdigest())})
            repacked = directory / "repacked.tar"
            Dataset("wf", database).compact_archive([output], repacked)
            self.assertEqual(output.read_bytes(), repacked.read_bytes())

    def test_given_a_linked_archive_and_local_supplement_when_compacted_then_both_are_verified(self):
        red = b64decode("UklGRhwAAABXRUJQVlA4TA8AAAAvAAAAAAcQ/Y/+ByKi/wEA")
        blue = b64decode("UklGRhwAAABXRUJQVlA4TBAAAAAvAAAAAAdQwOh//wMR0f8A")
        old_source = f"crawl-screenshots/{'a' * 64}/{'b' * 64}.png"
        new_source = f"crawl-screenshots/{'a' * 64}/{'c' * 64}.png"
        locator = "github:owner/repo:42"
        with TemporaryDirectory() as working:
            directory = Path(working)
            old, new, output = (directory / name for name in ("old.tar", "new.tar", "output.tar"))
            write_screenshot_archive(old, [(old_source, "1" * 64, red)])
            write_screenshot_archive(new, [(new_source, "2" * 64, blue)])
            database = directory / "crawl.sqlite"
            with closing(sqlite3.connect(database)) as connection, connection:
                connection.execute("CREATE TABLE snapshots(screenshot, screenshot_sha256)")
                connection.execute("CREATE TABLE transitions(before_screenshot, after_screenshot)")
                connection.execute("CREATE TABLE screenshot_archives(id, archive_sha256)")
                connection.execute("INSERT INTO snapshots VALUES (?, ?)", (old_source, "1" * 64))
                connection.execute("INSERT INTO transitions VALUES (?, ?)", (old_source, new_source))
                connection.execute("INSERT INTO screenshot_archives VALUES (?, ?)",
                                   (locator, sha256(old.read_bytes()).hexdigest()))

            dataset = Dataset("wf", database)
            with patch("fuzzer.infrastructure.repository_artifact.download", return_value=nullcontext(old)) as download:
                receipt = dataset.compact_archive([new], output, include_linked=True)
            download.assert_called_once_with(locator)
            self.assertEqual(receipt["uniqueImages"], 2)
            manifest = image_archive.verify(output)["images"]
            self.assertEqual({row["source"] for row in manifest}, {old_source, new_source})

            saved = output.read_bytes()
            write_screenshot_archive(old, [(old_source, "1" * 64, blue)])
            with patch("fuzzer.infrastructure.repository_artifact.download", return_value=nullcontext(old)):
                with self.assertRaisesRegex(ValueError, "no longer matches its SQLite reference"):
                    dataset.compact_archive([new], output, include_linked=True)
            self.assertEqual(output.read_bytes(), saved)

    def test_given_a_missing_indexed_version_when_compacted_then_existing_archive_is_preserved(self):
        red = b64decode("UklGRhwAAABXRUJQVlA4TA8AAAAvAAAAAAcQ/Y/+ByKi/wEA")
        source = f"crawl-screenshots/{'a' * 64}/{'b' * 64}.png"
        with TemporaryDirectory() as working:
            directory = Path(working)
            archive, output = directory / "input.tar", directory / "output.tar"
            write_screenshot_archive(archive, [(source, "1" * 64, red)])
            output.write_bytes(archive.read_bytes())
            database = directory / "crawl.sqlite"
            with closing(sqlite3.connect(database)) as connection, connection:
                connection.execute("CREATE TABLE snapshots(screenshot, screenshot_sha256)")
                connection.execute("CREATE TABLE transitions(before_screenshot, after_screenshot)")
                connection.execute("INSERT INTO snapshots VALUES (?, ?)", (source, "2" * 64))

            with self.assertRaisesRegex(ValueError, "No archived screenshot matches the SQLite hash"):
                Dataset("wf", database).compact_archive([archive], output)

            self.assertEqual(output.read_bytes(), archive.read_bytes())

    def test_given_a_journey_with_a_detour_and_a_replay_failure_when_compared_then_both_are_reported(self):
        plan = {"met": True, "checks": {"kind": "visible", "selector": {"id": "complete"}}}
        steps = [{"source": "root", "action": "open", "destination": "side"},
                 {"source": "side", "action": "confirm", "destination": "done"}]
        path = {"name": "review", "destination": "done", "steps": steps, "completion": json.dumps(plan)}
        route = [{"screen": step["source"], "target": step["action"], "nextScreen": step["destination"]}
                 for step in steps]
        baseline = {"name": "review", "route": route, "pathDurationMs": 900, **plan}
        failure = {"name": "review", "route": route, "pathDurationMs": 800, "met": False, "error": "checkpoint changed"}
        graph = {
            "start": "root",
            "screens": {"root": {"open": {"side": {"durationMs": 350}}, "shortcut": {"done": {}}},
                        "side": {"confirm": {"done": {"durationMs": 150}}}},
            "blocked": {"side": {"confirm": "checkpoint changed"}},
            "journeyReplays": {"journey": [baseline, failure]},
        }

        comparison = path_metrics(graph, path)

        self.assertEqual(comparison["actionCount"], 2)
        self.assertEqual(comparison["shortestActions"], 1)
        self.assertEqual(comparison["detourActions"], 1)
        self.assertEqual(comparison["timeToCompletionMs"], 900)
        self.assertEqual(comparison["recordedActionMs"], 500)
        self.assertEqual(comparison["blockedSteps"], [{"step": 1, "reason": "checkpoint changed"}])
        self.assertEqual(comparison["replayDeviations"], [failure])
