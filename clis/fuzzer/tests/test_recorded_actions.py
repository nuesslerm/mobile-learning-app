import json
from contextlib import closing
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory
import unittest

from fuzzer.domain.action_priority import RuntimeControl
from fuzzer.domain.recorded_actions import ActionIndex, MappedAction, RecordedAction
from fuzzer.infrastructure.recorded_actions import observed_links


class RecordedActionsTests(unittest.TestCase):
    def test_given_alternative_destinations_when_a_path_replays_then_each_candidate_keeps_its_own_status(self) -> None:
        control: RuntimeControl = {"selector": "Continue", "strategy": "id", "verb": "tap-on"}
        index = ActionIndex([
            MappedAction("first", "/list", "/details/[id]", "route", control),
            MappedAction("second", "/list", "/search", "route", control),
            MappedAction("other-screen", "/other", "/details/[id]", "route", control),
        ])

        result = index.match(RecordedAction("/list", "/details/1", "one", "two", control, True, True))

        self.assertEqual(result, [
            {"candidate": "first", "status": "replay-verified"},
            {"candidate": "second", "status": "inferred"},
        ])
        self.assertEqual(
            index.match(RecordedAction("/list", "/elsewhere", "one", "two", control, True, True)),
            [{"candidate": "first", "status": "deviating"}, {"candidate": "second", "status": "deviating"}],
        )

    def test_given_a_same_route_control_when_only_an_expected_step_exists_then_it_stays_inferred(self) -> None:
        control: RuntimeControl = {"selector": "Search", "strategy": "id", "verb": "input-text"}
        index = ActionIndex([MappedAction("query", "/list", "/list", "state", control)])

        pending = index.match(RecordedAction("/list", "/list", "one", "two", control, False, False))
        observed = index.match(RecordedAction("/list", "/list", "one", "two", control, True, False))
        replay = index.match(RecordedAction("/list", "/list", "one", "two", control, True, True))
        unmatched = index.match(RecordedAction("/other", "/other", "one", "two", control, True, True))

        self.assertEqual(pending, [{"candidate": "query", "status": "inferred"}])
        self.assertEqual(observed, [{"candidate": "query", "status": "observed"}])
        self.assertEqual(replay, [{"candidate": "query", "status": "replay-verified"}])
        self.assertEqual(unmatched, [])

    def test_given_a_selector_template_when_replayed_then_a_matching_route_shape_is_observed(self) -> None:
        control: RuntimeControl = {"selector": "Problem-", "strategy": "id", "verb": "tap-on"}
        index = ActionIndex([MappedAction("problem", "/list", "/details/[id]", "route", control, template_suffix="")])

        result = index.match(RecordedAction("/list", "/details/2", "one", "two",
                                            {**control, "selector": "Problem-1"}, True, True))

        self.assertEqual(result, [{"candidate": "problem", "status": "observed"}])

    def test_given_saved_paths_when_exported_then_shared_steps_and_unmatched_actions_are_retained(self) -> None:
        with TemporaryDirectory() as temp:
            root = Path(temp)
            database = root / "crawl.sqlite"
            migrations = Path(__file__).resolve().parents[3] / "dbs/fuzzer-store/src/infrastructure/migrations"
            with closing(sqlite3.connect(database)) as db, db:
                for migration in sorted(migrations.glob("*.sql")):
                    db.executescript(migration.read_text().replace("{primary_key}", "archive, source, source_sha256"))
                db.executescript("""
                    INSERT INTO fixtures VALUES ('fixture', 'browser');
                    INSERT INTO builds VALUES ('build');
                    INSERT INTO crawls VALUES ('crawl', 'fixture', 'browser', 'build', 'one', '{}');
                    INSERT INTO snapshots (crawl, fingerprint, identity) VALUES
                       ('crawl', 'one', '{"route":"/list"}'), ('crawl', 'two', '{"route":"/details/1"}');
                    INSERT INTO interactions VALUES
                       ('crawl', 'one', 'open', '{"strategy":"id","selector":"Open-1","verb":"tap-on"}', 'verified', NULL),
                       ('crawl', 'two', 'back', '{"verb":"back"}', 'verified', NULL);
                    INSERT INTO transitions VALUES
                       ('crawl', 'one', 'open', 'two', '{}', NULL, NULL),
                       ('crawl', 'two', 'back', 'one', '{}', NULL, NULL);
                    INSERT INTO paths VALUES
                       ('crawl', 'p1', 'recorded', NULL, 'one', NULL),
                       ('crawl', 'p2', 'shortest', NULL, 'two', NULL),
                       ('crawl', 'p3', 'shortest', NULL, 'one', NULL);
                    INSERT INTO path_steps VALUES
                       ('crawl', 'p1', 0, 'one', 'open', 'two'), ('crawl', 'p1', 1, 'two', 'back', 'one'),
                       ('crawl', 'p2', 0, 'one', 'open', 'two');
                """)
            mapping = {
                "schema": "fuzzer-interaction-map/1",
                "interactions": [
                    {"id": "open", "route": "/list", "event": "onOpen",
                     "selector": {"strategy": "id", "templateParts": ["Open-", ""]}},
                    {"id": "other", "route": "/list",
                     "selector": {"strategy": "id", "templateParts": ["Open-", "-extra"]}},
                    {"id": "external", "route": "/list",
                     "selector": {"strategy": "id", "templateParts": ["Open-", ""]}},
                ],
                "graph": {
                    "nodes": [
                        {"id": "base", "route": "/list", "state": {"kind": "base"}},
                        {"id": "detail", "route": "/details/[id]", "state": {"kind": "base"}},
                        {"id": "site", "route": "/list", "state": {"kind": "external"}},
                    ],
                    "edges": [
                        {"action": "open", "from": "base", "to": "detail"},
                        {"action": "other", "from": "base", "to": "detail"},
                        {"action": "external", "from": "base", "to": "site"},
                    ],
                },
            }

            manifest = observed_links(database, mapping, root / "export")
            key = manifest["shards"][0]["key"]
            shard = json.loads((root / "export" / f"{key}.json").read_text())

        self.assertEqual(manifest["counts"], {"paths": 3, "steps": 2, "stepReferences": 3})
        self.assertEqual(manifest["actions"], {
            "open": [{"shard": key, "paths": 2}], "external": [{"shard": key, "paths": 2}],
        })
        self.assertEqual([path["steps"] for path in shard["paths"]], [[0, 1], [0], []])
        self.assertEqual(shard["steps"][0]["staticActions"], [
            {"candidate": "open", "status": "observed"}, {"candidate": "external", "status": "inferred"},
        ])
        self.assertEqual(shard["steps"][1]["staticActions"], [])
