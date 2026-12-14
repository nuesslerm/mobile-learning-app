"""wf entry point for checking the fuzzer driver against a fixture."""

import argparse
import json
import os
import sqlite3
from pathlib import Path
import subprocess
import sys
from uuid import uuid4

from .domain.interaction import DriverError, literal_selector, visible_labels
from .infrastructure.driver import HarnessDriver
from .infrastructure.planner import InvalidDecision, choose_tap
from .infrastructure import crawl
from .infrastructure import analysis
from .infrastructure import desktop_fixture
from .application import feature_test
from .infrastructure import image_archive
from .application import path_flow
from .infrastructure import prompt_queue
from .infrastructure import repository_artifact
from .application import replay as replay_flow
from .infrastructure.dataset import Dataset
from .infrastructure.paths import PathStore, read_document
from .infrastructure.command_trace import CommandTrace
from .infrastructure.validators import Validation


SCHEMA = "fuzzer-probe/1"


class Parser(argparse.ArgumentParser):
    def error(self, message: str) -> None:
        print(json.dumps({"schema": SCHEMA, "ok": False, "error": message}))
        self.exit(2)


def _parse() -> argparse.Namespace:
    parser = Parser(prog="wf fuzzer")
    parser.add_argument("--wf", required=True, help=argparse.SUPPRESS)
    common = Parser(add_help=False)
    common.add_argument("--platform", required=True, choices=["browser", "ios", "android"])
    common.add_argument("--device")
    common.add_argument("--ios-driver", choices=["appium", "idb"])
    common.add_argument("--open")
    common.add_argument("--validate", type=Path)
    path = Parser(add_help=False)
    path.add_argument("--store", required=True, type=Path)
    path.add_argument("--fixture", required=True)
    verbs = parser.add_subparsers(dest="verb", required=True)
    probe = verbs.add_parser("probe", parents=[common])
    selectors = probe.add_mutually_exclusive_group()
    selectors.add_argument("--tap-id")
    selectors.add_argument("--tap-text")
    explore = verbs.add_parser("explore", parents=[common])
    explore.add_argument("--goal", required=True)
    explore.add_argument("--candidate-text", required=True, action="append")
    record = verbs.add_parser("record", parents=[common, path])
    record.add_argument("--plan", required=True, type=Path)
    record.add_argument("--feature", required=True)
    replay = verbs.add_parser("replay", parents=[common, path])
    replay.add_argument("--checkpoint", required=True)
    target = replay.add_mutually_exclusive_group(required=True)
    target.add_argument("--feature")
    target.add_argument("--command")
    replay.add_argument("--recover-with-text", action="append", default=[])
    test = verbs.add_parser("test", parents=[common])
    test.add_argument("target", choices=["feature"])
    test.add_argument("goal")
    test.add_argument("--catalog", type=Path, default=Path("fuzzer-features.json"))
    test.add_argument("--store", required=True, type=Path)
    test.add_argument("--find-cmds", action="append", default=[], metavar="COMMAND")
    test.add_argument("--command-trace", type=Path)
    crawl_parser = verbs.add_parser("crawl", parents=[common, path])
    crawl_parser.add_argument("--catalog", type=Path, required=True)
    crawl_parser.add_argument("--build", required=True, help="Build identity for this graph")
    crawl_parser.add_argument("--max-actions", type=int, default=25)
    crawl_parser.add_argument("--traversal", choices=["bfs", "dfs", "ranked"], default="bfs")
    crawl_parser.add_argument("--ranked-map", type=Path, help="Prioritize controls from an interaction map ranked against a crawl")
    crawl_parser.add_argument("--journey", help="Check a named journey from the fixture catalog")
    crawl_parser.add_argument("--database", type=Path, help="Persist this crawl in the SQLite dataset")
    mode = crawl_parser.add_mutually_exclusive_group()
    mode.add_argument("--from-build")
    mode.add_argument("--replay-to", help="Verify the shortest saved path to a screen fingerprint")
    mode.add_argument("--recover-to", help="Reattach an archived destination after two exact replays")
    crawl_parser.add_argument("--recover", action="store_true", help="Use the planner after a rejected fixture action")
    verbs.add_parser("check-code", help="Check analyzer types, Python annotations and types, and fuzzer boundaries")
    interaction_map = verbs.add_parser("interaction-map", help="Extract a source-only interaction inventory")
    interaction_map.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    interaction_map.add_argument("--app", type=Path, default=Path("frontend/mla-tamagui"))
    interaction_map.add_argument("--out", type=Path, help="Write the full map to this JSON file")
    interaction_map.add_argument("--rank-against", type=Path, metavar="SQLITE",
                                 help="Rank static actions using a saved crawl database")
    interaction_map.add_argument("--changed", action="append", default=[], help="Prioritize this repository-relative file")
    contracts = verbs.add_parser("navigation-contracts", help="Plan and verify source-derived navigation checks")
    contracts.add_argument("--map", type=Path, required=True)
    contracts.add_argument("--out", type=Path, help="Write the plan or verification receipt as JSON")
    contracts.add_argument("--verify", metavar="CONTRACT_ID", help="Replay a runnable sidebar child-return check")
    contracts.add_argument("--reset", help="Browser fixture reset URL for verification")
    contracts.add_argument("--device", help="Use an existing browser device")
    contracts.add_argument("--screenshots", type=Path, help="Save verification screenshots in this directory")
    contracts.add_argument("--rank-against", type=Path, metavar="SQLITE",
                           help="Rank executable sidebar checks against a saved crawl")
    contracts.add_argument("--task-route", action="append", default=[], help="Prioritize a task route")
    contracts.add_argument("--changed", action="append", default=[], help="Prioritize this repository-relative file")
    contracts.add_argument("--limit", type=int, help="Maximum number of ranked checks")
    contracts.add_argument("--record-to", type=Path, metavar="SQLITE", help="Save the verification in a crawl database")
    contracts.add_argument("--crawl-id", help="Crawl to associate with the verification")

    dataset = verbs.add_parser("dataset").add_subparsers(dest="dataset_op", required=True)
    database = Parser(add_help=False)
    database.add_argument("--database", required=True, type=Path)
    import_store = dataset.add_parser("import", parents=[database])
    import_store.add_argument("--store", required=True, type=Path, action="append")
    import_store.add_argument("--runs-only", action="store_true", help="link run recordings without replacing saved graphs")
    scope = Parser(add_help=False)
    scope.add_argument("--platform", required=True, choices=["browser", "ios", "android"])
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
    fixture_tools = verbs.add_parser("fixture").add_subparsers(dest="fixture_op", required=True)
    serve_fixture = fixture_tools.add_parser("serve")
    serve_fixture.add_argument("--export", type=Path, default=Path("frontend/mla-tamagui/dist"))
    serve_fixture.add_argument("--out", required=True, type=Path)
    serve_fixture.add_argument("--port", type=int, default=0)
    queue = verbs.add_parser("queue").add_subparsers(dest="queue_op", required=True)
    socket = Parser(add_help=False)
    socket.add_argument("--socket", type=Path, required=True)
    run = queue.add_parser("run", parents=[socket, common])
    run.add_argument("--events", type=Path, required=True)
    run.add_argument("--candidate-text", action="append", default=[])
    run.add_argument("--fixture-anchor", action="append", default=[], metavar="LABEL",
                     help="iOS label that identifies the fixture where the model may read the whole accessibility tree")
    run.add_argument("--ios-app-tree", metavar="APP_LABEL",
                     help="discover controls across the named iOS application, including its presented screens")
    run.add_argument("--command-trace", type=Path)
    run.add_argument("--max-actions", type=int, default=10)
    run.add_argument("--min-actions", type=int, default=0,
                     help="attempt this many exploratory actions before returning unmet when choices remain")
    add = queue.add_parser("add", parents=[socket])
    add.add_argument("goal")
    add.add_argument("--expect-text")
    add.add_argument("--expect-command")
    add.add_argument("--compose", help="exact synthetic text available as an iOS fixture action")
    add.add_argument("--compose-anchor", metavar="LABEL", help="required fixture label when entering --compose")
    queue.add_parser("steer", parents=[socket]).add_argument("note")
    queue.add_parser("stop", parents=[socket])
    args = parser.parse_args()
    if args.verb == "navigation-contracts" and bool(args.verify) != bool(args.reset):
        parser.error("--verify and --reset must be supplied together")
    if args.verb == "navigation-contracts":
        if bool(args.record_to) != bool(args.crawl_id) or (args.record_to and not args.verify):
            parser.error("--record-to and --crawl-id must be supplied together with --verify")
        if (args.task_route or args.changed or args.limit is not None) and not args.rank_against:
            parser.error("--task-route, --changed and --limit require --rank-against")
        if args.rank_against and args.verify:
            parser.error("Rank and verify in separate invocations")
    if args.verb == "crawl" and (args.validate or args.open):
        parser.error("crawl reads the fixture reset and action policy from --catalog")
    if args.verb == "test" and args.validate is not None:
        parser.error("test reads each completion plan from the feature catalog")
    if args.verb == "queue" and args.queue_op == "run" and args.validate is not None:
        parser.error("set queue goal and optional checks with queue add")
    if args.verb == "queue" and args.queue_op == "run" and (args.fixture_anchor or args.ios_app_tree) and args.platform != "ios":
        parser.error("--fixture-anchor and --ios-app-tree require the iOS accessibility tree")
    if args.verb == "queue" and args.queue_op == "add" and bool(args.compose) != bool(args.compose_anchor):
        parser.error("--compose and --compose-anchor must be supplied together")
    return args


def _planner_choice(goal, choices, *, direct=False):
    key = os.environ.get("MINIMAX_API_KEY")
    if not key:
        raise DriverError("planner", "MINIMAX_API_KEY is required for exploration")
    try:
        return choose_tap(goal, choices, key, direct=direct)
    except (InvalidDecision, RuntimeError) as error:
        raise DriverError("planner", str(error)) from error
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        raise DriverError("planner", f"could not read a text decision ({type(error).__name__})") from error


def _inspect(driver, args):
    report = {"before": driver.observe()}
    if args.verb == "explore":
        offered = visible_labels(report["before"])
        choices = [label for label in dict.fromkeys(args.candidate_text) if label in offered]
        if not choices:
            raise DriverError("planner", "none of the approved controls are visible")
        choice = _planner_choice(args.goal, choices)
        driver.tap("text", literal_selector(choice))
        report["action"] = {"verb": "tap-on", "text": choice}
    elif args.tap_id is not None:
        driver.tap("id", args.tap_id)
    elif args.tap_text is not None:
        driver.tap("text", args.tap_text)
    else:
        return report
    report["after"] = driver.observe()
    return report


def _dispatch(driver, args, validate):
    if args.verb in ("probe", "explore"):
        result = _inspect(driver, args)
        if validate:
            validate()
        return result
    store = PathStore(args.store)
    scope = {"fixture": args.fixture, "platform": args.platform, "feature": args.feature}
    if args.verb == "record":
        return path_flow.record(driver, store, plan=json.loads(args.plan.read_text()), validate=validate, **scope)
    choices = tuple(dict.fromkeys(args.recover_with_text))
    return replay_flow.run(driver, store, start=args.checkpoint, command=args.command, **scope,
                           choose=_planner_choice if choices else None, approved=choices, validate=validate)


def main() -> int:
    args = _parse()
    report = {"schema": f"fuzzer-{args.verb}/1"}
    if hasattr(args, "platform"):
        report["platform"] = args.platform
    def open_driver():
        return HarnessDriver.connect(args.wf, args.platform, device=args.device, ios_driver=args.ios_driver)

    try:
        if args.verb == "fixture":
            return desktop_fixture.serve(args.export, args.out, args.port)
        if args.verb == "check-code":
            from .infrastructure.code_checks import check

            report.update(check(Path(__file__).resolve().parents[2]))
        elif args.verb == "interaction-map":
            mapping = analysis.interaction_map(args.root, args.app)
            if args.changed and args.rank_against is None:
                raise ValueError("--changed requires --rank-against")
            if args.rank_against is not None:
                from .infrastructure.action_priority import rank_map

                try:
                    mapping["priorities"] = rank_map(mapping, args.rank_against, set(args.changed))
                except sqlite3.Error as error:
                    raise ValueError(f"Could not read the ranking dataset: {error}") from error
            if args.out:
                args.out.parent.mkdir(parents=True, exist_ok=True)
                args.out.write_text(json.dumps(mapping, indent=2) + "\n", encoding="utf-8")
                report.update(out=str(args.out.resolve()), routes=len(mapping["routes"]),
                              interactions=len(mapping["interactions"]))
            else:
                report.update(mapping)
            report["ok"] = True
        elif args.verb == "navigation-contracts":
            from .application import navigation_contracts

            planned = analysis.plan(json.loads(args.map.read_text(encoding="utf-8")))
            if args.verify:
                case = next((item for item in planned["checks"] if item["id"] == args.verify), None)
                if case is None:
                    raise ValueError(f"Unknown navigation contract {args.verify}")
                if args.screenshots:
                    args.screenshots.mkdir(parents=True, exist_ok=True)
                with HarnessDriver.connect(args.wf, "browser", device=args.device) as driver:
                    checked = navigation_contracts.verify_sidebar_child(driver, case, args.reset, args.screenshots)
                report.update(verification=checked, ok=checked["passed"])
                if args.record_to:
                    from .infrastructure.dataset import run_request
                    from .infrastructure.navigation_priority import evidence

                    dataset = Dataset(args.wf, args.record_to)
                    try:
                        history, _, _ = evidence(args.record_to)
                    except sqlite3.Error as error:
                        raise ValueError(f"Could not read the verification dataset: {error}") from error
                    matching = history.get((checked["childSelector"], checked["route"], checked["child"]), [])
                    report["contract"] = case
                    report["priorTransitions"] = [row for row in matching if row["crawl"] == args.crawl_id]
                    run = {"kind": "replay", "verdict": "pass" if checked["passed"] else "fail",
                           "durationMs": checked["durationMs"], "report": json.dumps(report), "recordings": []}
                    request = run_request(args.crawl_id, run, known_id=f"nav-{uuid4().hex}")
                    dataset.send([request])
                    report["storedRun"] = request["run"]["id"]
            else:
                report.update(planned, ok=True)
                if args.rank_against:
                    from .infrastructure.navigation_priority import rank

                    try:
                        report["rankedChecks"] = rank(planned, args.rank_against, task_routes=args.task_route,
                                                      changed=args.changed, limit=args.limit)
                    except sqlite3.Error as error:
                        raise ValueError(f"Could not read the ranking dataset: {error}") from error
            if args.out:
                args.out.parent.mkdir(parents=True, exist_ok=True)
                args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
                if not args.verify:
                    report = {"schema": report["schema"], "ok": True, "out": str(args.out.resolve()),
                              "checks": len(planned["checks"]), "risks": len(planned["risks"]),
                              "rankedChecks": len(report.get("rankedChecks", []))}
        elif args.verb == "dataset":
            if args.dataset_op == "archive":
                report.update(image_archive.create(args.store, args.out))
            elif args.dataset_op == "stage":
                report.update(repository_artifact.stage(args.directory, args.revision))
            elif args.dataset_op == "replay-links":
                from .infrastructure.paths import _write
                from .infrastructure.recorded_actions import replay_links

                try:
                    links = replay_links(args.database, read_document(args.map), args.replay)
                except sqlite3.Error as error:
                    raise ValueError(f"Could not read replay evidence from SQLite: {error}") from error
                _write(args.out, links)
                report.update(out=str(args.out.resolve()), paths=len(links["paths"]), actions=len(links["actions"]))
            elif args.dataset_op == "observed-links":
                from .infrastructure.recorded_actions import observed_links

                try:
                    manifest = observed_links(args.database, read_document(args.map), args.directory)
                except sqlite3.Error as error:
                    raise ValueError(f"Could not read observed paths from SQLite: {error}") from error
                report.update(out=str((args.directory / "index.json").resolve()), shards=len(manifest["shards"]),
                              actions=len(manifest["actions"]), **manifest["counts"])
            else:
                dataset = Dataset(args.wf, args.database)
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
            report["ok"] = True
        elif args.verb == "queue":
            if args.queue_op == "run":
                from contextlib import contextmanager

                @contextmanager
                def queued_driver():
                    with open_driver() as driver:
                        if args.open:
                            driver.open(args.open)
                        yield driver

                report.update(prompt_queue.serve(
                    args.socket, args.events, queued_driver, lambda goal, choices: _planner_choice(goal, choices, direct=True),
                    approved=args.candidate_text, platform=args.platform,
                    command_trace=args.command_trace, max_actions=args.max_actions, min_actions=args.min_actions,
                    fixture_anchors=args.fixture_anchor, ios_app_tree=args.ios_app_tree,
                ))
                report["ok"] = True
            else:
                message = {"op": args.queue_op}
                if args.queue_op == "add":
                    message["goal"] = args.goal
                    if args.expect_text:
                        message["expectText"] = args.expect_text
                    if args.expect_command:
                        message["expectCommand"] = args.expect_command
                    if args.compose:
                        message["compose"] = {"text": args.compose, "anchor": args.compose_anchor}
                elif args.queue_op == "steer":
                    message["note"] = args.note
                report.update(prompt_queue.request(args.socket, message))
        elif args.verb == "crawl":
            priorities = None
            if args.ranked_map is not None:
                from .infrastructure.action_priority import load_priorities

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
            with open_driver() as driver:
                report.update(crawl.run(driver, PathStore(args.store), fixture, platform=args.platform,
                                        build=args.build, budget=args.max_actions, from_build=args.from_build,
                                        choose=_planner_choice if args.recover else None, destination=args.replay_to,
                                        traversal=args.traversal, journey=journey, recover_to=args.recover_to,
                                        dataset=Dataset(args.wf, args.database) if args.database else None, priorities=priorities))
            report["ok"] = report.get("journey", {}).get("met", True)
        elif args.verb == "test":
            report.update(feature_test.run_cases(
                open_driver, PathStore(args.store), catalog=args.catalog,
                validation_factory=Validation, trace_factory=CommandTrace, read_catalog=read_document,
                goal=args.goal, platform=args.platform, url=args.open, choose=_planner_choice,
                command_trace=args.command_trace, find_cmds=args.find_cmds,
            ))
        else:
            with open_driver() as driver:
                if args.open:
                    driver.open(args.open)
                monitor = Validation(args.validate) if args.validate else None

                def validate():
                    result = monitor.wait(driver)
                    report["validation"] = result
                    if not result["met"]:
                        raise DriverError("validate", "Completion conditions were not met")
                    return result["commands"]

                report.update(_dispatch(driver, args, validate if monitor else None))
            report["ok"] = True
    except DriverError as error:
        if isinstance(error, replay_flow.ReplayError):
            report.update(error.report)
        report.update(ok=False, error=str(error), verb=error.verb, evidence=error.evidence)
        if isinstance(error.__cause__, DriverError):
            report["cleanupError"] = str(error.__cause__)
    except (OSError, ValueError) as error:
        report.update(ok=False, error=str(error))
    print(json.dumps(report))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
