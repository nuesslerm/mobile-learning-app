"""`wf ui crawl`: walks a fixture and keeps what it reached, the dataset of those walks, and the fixtures it serves."""

import argparse
import json
from pathlib import Path
import sqlite3

from ..infrastructure import app_export, crawl, desktop_fixture, image_archive, repository_artifact, targets, update_server
from ..infrastructure.action_priority import load_priorities
from ..infrastructure.dataset import Dataset
from ..infrastructure.paths import PathStore, read_document, write_document
from ..infrastructure.recorded_actions import observed_links, replay_links
from .command import PLATFORMS, Report, Verbs, device_flags, open_driver, planner_choice, store_flags


def add(verbs: Verbs) -> None:
    walk = verbs.add_parser("crawl", parents=[device_flags(), store_flags()])
    walk.set_defaults(run=_crawl, schema="fuzzer-crawl/1", problem=_crawl_problem)
    walk.add_argument("--catalog", type=Path, required=True)
    walk.add_argument("--build", required=True, help="Build identity for this graph")
    walk.add_argument("--max-actions", type=int, default=25)
    walk.add_argument("--traversal", choices=["bfs", "dfs", "ranked"], default="bfs")
    walk.add_argument("--ranked-map", type=Path, help="Prioritize controls from an interaction map ranked against a crawl")
    walk.add_argument("--journey", help="Check a named journey from the fixture catalog")
    walk.add_argument("--database", type=Path, help="Persist this crawl in the SQLite dataset")
    mode = walk.add_mutually_exclusive_group()
    mode.add_argument("--from-build")
    mode.add_argument("--replay-to", help="Verify the shortest saved path to a screen fingerprint")
    mode.add_argument("--recover-to", help="Reattach an archived destination after two exact replays")
    walk.add_argument("--recover", action="store_true", help="Use the planner after a rejected fixture action")
    walk.add_argument("--targets", type=Path, metavar="LIST", help="Visit exactly the screens of a list `wf ui chart` wrote")
    _add_dataset(verbs.add_parser("crawl dataset"))
    fixture = verbs.add_parser("crawl fixture").add_subparsers(dest="fixture_op", required=True)
    build = fixture.add_parser("build", help="Build the app on its scenarios, in one skin")
    build.set_defaults(run=_build, schema="fuzzer-fixture/1")
    build.add_argument("--skin", required=True, choices=app_export.SKINS)
    build.add_argument("--platform", required=True, choices=sorted(app_export.PLATFORMS))
    build.add_argument("--out", required=True, type=Path)
    serve = fixture.add_parser("serve")
    serve.set_defaults(run=_serve, schema="fuzzer-fixture/1")
    serve.add_argument("--export", type=Path, default=Path("frontend/mla-tamagui/dist"))
    serve.add_argument("--out", required=True, type=Path)
    serve.add_argument("--port", type=int, default=0)


def _add_dataset(parser: argparse.ArgumentParser) -> None:
    parser.set_defaults(run=_dataset, schema="fuzzer-dataset/1")
    dataset = parser.add_subparsers(dest="dataset_op", required=True)
    database = argparse.ArgumentParser(add_help=False)
    database.add_argument("--database", required=True, type=Path)
    import_store = dataset.add_parser("import", parents=[database])
    import_store.add_argument("--store", required=True, type=Path, action="append")
    import_store.add_argument("--runs-only", action="store_true", help="link run recordings without replacing saved graphs")
    scope = argparse.ArgumentParser(add_help=False)
    scope.add_argument("--platform", required=True, choices=PLATFORMS)
    scope.add_argument("--fixture", required=True)
    scope.add_argument("--build", required=True)
    disposition_import = dataset.add_parser("import-dispositions", parents=[database],
                                            help="Import exact action dispositions from a JSON array")
    disposition_import.add_argument("--manifest", type=Path, required=True)
    dataset.add_parser("dispositions", parents=[database, scope],
                       help="List dispositions for pending actions in the current saved observation")
    journey_query = dataset.add_parser("journey", parents=[database, scope])
    journey_query.add_argument("--journey", required=True)
    detached = dataset.add_parser(
        "detached", parents=[database, scope],
        description="Rank exact recovery witnesses by the pending actions one restored edge makes reachable.",
    )
    detached.add_argument("--limit", type=int, default=20, help="maximum number of ranked recovery candidates")
    comparison = dataset.add_parser("compare", parents=[database, scope])
    comparison.add_argument("--journey", required=True)
    comparison.add_argument("--from-build", required=True)
    replay_links = dataset.add_parser("replay-links", parents=[database], help="Export exact replay paths and their static map backlinks")
    replay_links.add_argument("--map", type=Path, required=True)
    replay_links.add_argument("--replay", action="append", default=[], help="Select a saved replay ID")
    replay_links.add_argument("--out", type=Path, required=True)
    observed_links = dataset.add_parser("observed-links", parents=[database], help="Export all saved observed paths in per-crawl files")
    observed_links.add_argument("--map", type=Path, required=True)
    observed_links.add_argument("--directory", type=Path, required=True)
    archive = dataset.add_parser("archive")
    archive.add_argument("--store", required=True, type=Path, action="append")
    archive.add_argument("--out", required=True, type=Path)
    compact = dataset.add_parser("compact-archive", parents=[database])
    compact.add_argument("--archive", required=True, type=Path, action="append")
    compact.add_argument("--include-linked", action="store_true", help="Download and verify archives linked in SQLite")
    compact.add_argument("--out", required=True, type=Path)
    stage = dataset.add_parser("stage")
    stage.add_argument("--directory", required=True, type=Path)
    stage.add_argument("--revision", required=True)
    link = dataset.add_parser("link-artifact", parents=[database])
    link.add_argument("--repo", required=True)
    link.add_argument("--artifact", required=True)
    link.add_argument("--run")
    screenshot = dataset.add_parser("screenshot", parents=[database, scope])
    screenshot.add_argument("--fingerprint", required=True)
    screenshot.add_argument("--out", required=True, type=Path)


def _build(args: argparse.Namespace, report: Report) -> None:
    report.update(app_export.build(Path("frontend/mla-tamagui"), args.skin, args.platform, args.out), ok=True)


def _serve(args: argparse.Namespace, _report: Report) -> int:
    server = update_server if update_server.is_update(args.export) else desktop_fixture
    return server.serve(args.export, args.out, args.port)


def _crawl_problem(args: argparse.Namespace) -> str | None:
    return "crawl reads the fixture reset and action policy from --catalog" if args.validate or args.open else None


def _visit(args: argparse.Namespace, report: Report) -> None:
    fixture = crawl.catalog_fixture(args.catalog, args.fixture)
    with open_driver(args) as driver:
        report.update(targets.run(driver, args.targets, fixture, store=args.store, platform=args.platform, build=args.build))
    report.update(schema="ui-targets/1", ok=True)


def _crawl(args: argparse.Namespace, report: Report) -> None:
    if args.targets:
        _visit(args, report)
        return
    priorities = None
    if args.ranked_map is not None:
        if args.traversal != "ranked" or args.replay_to or args.recover_to:
            raise ValueError("--ranked-map requires --traversal ranked without a replay or recovery destination")
        priorities = load_priorities(args.ranked_map)
    fixture = crawl.catalog_fixture(args.catalog, args.fixture)
    journey = None
    if args.journey is not None:
        crawl.validate_fixture(fixture)
        plan = fixture.get("journeys", {}).get(args.journey)
        if not isinstance(plan, str) or not plan:
            raise ValueError(f"No journey named {args.journey!r} in fixture {args.fixture!r}")
        journey = (args.journey, args.catalog.parent / plan)
    with open_driver(args) as driver:
        report.update(crawl.run(driver, PathStore(args.store), fixture, platform=args.platform,
                                build=args.build, budget=args.max_actions, from_build=args.from_build,
                                choose=planner_choice if args.recover else None, destination=args.replay_to,
                                traversal=args.traversal, journey=journey, recover_to=args.recover_to,
                                dataset=Dataset(args.wf, args.database) if args.database else None, priorities=priorities))
    report["ok"] = report.get("journey", {}).get("met", True)


def _dataset(args: argparse.Namespace, report: Report) -> None:
    if args.dataset_op == "archive":
        report.update(image_archive.create(args.store, args.out))
    elif args.dataset_op == "stage":
        report.update(repository_artifact.stage(args.directory, args.revision))
    elif args.dataset_op == "replay-links":
        try:
            links = replay_links(args.database, read_document(args.map), args.replay)
        except sqlite3.Error as error:
            raise ValueError(f"Could not read replay evidence from SQLite: {error}") from error
        write_document(args.out, links)
        report.update(out=str(args.out.resolve()), paths=len(links["paths"]), actions=len(links["actions"]))
    elif args.dataset_op == "observed-links":
        try:
            manifest = observed_links(args.database, read_document(args.map), args.directory)
        except sqlite3.Error as error:
            raise ValueError(f"Could not read observed paths from SQLite: {error}") from error
        report.update(out=str((args.directory / "index.json").resolve()), shards=len(manifest["shards"]),
                      actions=len(manifest["actions"]), **manifest["counts"])
    else:
        _stored(args, Dataset(args.wf, args.database), report)
    report["ok"] = True


def _stored(args: argparse.Namespace, dataset: Dataset, report: Report) -> None:
    if args.dataset_op == "import":
        report.update(dataset.import_stores(args.store, runs_only=args.runs_only))
    elif args.dataset_op == "compact-archive":
        report.update(dataset.compact_archive(args.archive, args.out, include_linked=args.include_linked))
    elif args.dataset_op == "link-artifact":
        report.update(dataset.link_artifact(args.repo, args.artifact, args.run))
    elif args.dataset_op == "import-dispositions":
        report.update(dataset.save_dispositions(json.loads(args.manifest.read_text())))
    else:
        fixture = {"id": args.fixture}
        scope = crawl.graph_path(Path("."), fixture, args.platform, args.build).stem
        if args.dataset_op == "screenshot":
            report.update(dataset.screenshot(scope, args.fingerprint, args.out))
        elif args.dataset_op == "detached":
            report.update(dataset.detached(scope, limit=args.limit))
        elif args.dataset_op == "dispositions":
            report["dispositions"] = dataset.dispositions(scope)
        elif args.dataset_op == "compare":
            baseline = crawl.graph_path(Path("."), fixture, args.platform, args.from_build).stem
            report.update(dataset.compare_journey((baseline, scope), args.journey))
        else:
            report.update(dataset.journey(scope, args.journey))
