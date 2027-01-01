"""`wf ui fuzz`: single actions, recorded paths and goals, on a fixture a person or a planner names."""

import argparse
from collections.abc import Callable, Iterator
from contextlib import contextmanager
import json
from pathlib import Path
from typing import Any

from ..application import feature_test, path_flow
from ..application import replay as replay_flow
from ..domain.interaction import DriverError, literal_selector, visible_labels
from ..infrastructure import prompt_queue
from ..infrastructure.command_trace import CommandTrace
from ..infrastructure.driver import HarnessDriver
from ..infrastructure.paths import PathStore, read_document
from ..infrastructure.validators import Validation
from .command import Report, Verbs, device_flags, open_driver, planner_choice, store_flags

Validate = Callable[[], Any] | None


def add(verbs: Verbs) -> None:
    device, path = device_flags(), store_flags()
    probe = verbs.add_parser("fuzz probe", parents=[device])
    probe.set_defaults(run=_once, act=_inspect, schema="fuzzer-probe/1")
    selectors = probe.add_mutually_exclusive_group()
    selectors.add_argument("--tap-id")
    selectors.add_argument("--tap-text")
    explore = verbs.add_parser("fuzz explore", parents=[device])
    explore.set_defaults(run=_once, act=_inspect, schema="fuzzer-explore/1")
    explore.add_argument("--goal", required=True)
    explore.add_argument("--candidate-text", required=True, action="append")
    record = verbs.add_parser("fuzz record", parents=[device, path])
    record.set_defaults(run=_once, act=_record, schema="fuzzer-record/1")
    record.add_argument("--plan", required=True, type=Path)
    record.add_argument("--feature", required=True)
    replay = verbs.add_parser("fuzz replay", parents=[device, path])
    replay.set_defaults(run=_once, act=_replay, schema="fuzzer-replay/1")
    replay.add_argument("--checkpoint", required=True)
    target = replay.add_mutually_exclusive_group(required=True)
    target.add_argument("--feature")
    target.add_argument("--command")
    replay.add_argument("--recover-with-text", action="append", default=[])
    test = verbs.add_parser("fuzz test", parents=[device])
    test.set_defaults(run=_test, schema="fuzzer-test/1", problem=_test_problem)
    test.add_argument("target", choices=["feature"])
    test.add_argument("goal")
    test.add_argument("--catalog", type=Path, default=Path("fuzzer-features.json"))
    test.add_argument("--store", required=True, type=Path)
    test.add_argument("--find-cmds", action="append", default=[], metavar="COMMAND")
    test.add_argument("--command-trace", type=Path)
    _add_queue(verbs.add_parser("fuzz queue"), device)


def _add_queue(parser: argparse.ArgumentParser, device: argparse.ArgumentParser) -> None:
    parser.set_defaults(run=_queue, schema="fuzzer-queue/1", problem=_queue_problem)
    queue = parser.add_subparsers(dest="queue_op", required=True)
    socket = argparse.ArgumentParser(add_help=False)
    socket.add_argument("--socket", type=Path, required=True)
    run = queue.add_parser("run", parents=[socket, device])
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


def _inspect(driver: HarnessDriver, args: argparse.Namespace, validate: Validate) -> Report:
    report = {"before": driver.observe()}
    if args.verb == "fuzz explore":
        offered = visible_labels(report["before"])
        choices = [label for label in dict.fromkeys(args.candidate_text) if label in offered]
        if not choices:
            raise DriverError("planner", "none of the approved controls are visible")
        choice = planner_choice(args.goal, choices)
        driver.tap("text", literal_selector(choice))
        report["action"] = {"verb": "tap-on", "text": choice}
    elif args.tap_id is not None:
        driver.tap("id", args.tap_id)
    elif args.tap_text is not None:
        driver.tap("text", args.tap_text)
    if args.verb == "fuzz explore" or args.tap_id is not None or args.tap_text is not None:
        report["after"] = driver.observe()
    if validate:
        validate()
    return report


def _scope(args: argparse.Namespace) -> dict[str, str]:
    return {"fixture": args.fixture, "platform": args.platform, "feature": args.feature}


def _record(driver: HarnessDriver, args: argparse.Namespace, validate: Validate) -> Report:
    return path_flow.record(driver, PathStore(args.store), plan=json.loads(args.plan.read_text()), validate=validate, **_scope(args))


def _replay(driver: HarnessDriver, args: argparse.Namespace, validate: Validate) -> Report:
    choices = tuple(dict.fromkeys(args.recover_with_text))
    return replay_flow.run(driver, PathStore(args.store), start=args.checkpoint, command=args.command, **_scope(args),
                           choose=planner_choice if choices else None, approved=choices, validate=validate)


def _once(args: argparse.Namespace, report: Report) -> None:
    """One action, recording or replay in a session of its own."""
    with open_driver(args) as driver:
        if args.open:
            driver.open(args.open)
        monitor = Validation(args.validate) if args.validate else None

        def validate() -> Any:
            assert monitor is not None
            result = monitor.wait(driver)
            report["validation"] = result
            if not result["met"]:
                raise DriverError("validate", "Completion conditions were not met")
            return result["commands"]

        report.update(args.act(driver, args, validate if monitor else None))
    report["ok"] = True


def _test_problem(args: argparse.Namespace) -> str | None:
    return None if args.validate is None else "test reads each completion plan from the feature catalog"


def _test(args: argparse.Namespace, report: Report) -> None:
    report.update(feature_test.run_cases(
        lambda: open_driver(args), PathStore(args.store), catalog=args.catalog,
        validation_factory=Validation, trace_factory=CommandTrace, read_catalog=read_document,
        goal=args.goal, platform=args.platform, url=args.open, choose=planner_choice,
        command_trace=args.command_trace, find_cmds=args.find_cmds,
    ))


def _queue_problem(args: argparse.Namespace) -> str | None:
    if args.queue_op == "run" and args.validate is not None:
        return "set queue goal and optional checks with queue add"
    if args.queue_op == "run" and (args.fixture_anchor or args.ios_app_tree) and args.platform != "ios":
        return "--fixture-anchor and --ios-app-tree require the iOS accessibility tree"
    if args.queue_op == "add" and bool(args.compose) != bool(args.compose_anchor):
        return "--compose and --compose-anchor must be supplied together"
    return None


def _queue(args: argparse.Namespace, report: Report) -> None:
    if args.queue_op != "run":
        report.update(prompt_queue.request(args.socket, _message(args)))
        return

    @contextmanager
    def queued_driver() -> Iterator[HarnessDriver]:
        with open_driver(args) as driver:
            if args.open:
                driver.open(args.open)
            yield driver

    report.update(prompt_queue.serve(
        args.socket, args.events, queued_driver, lambda goal, choices: planner_choice(goal, choices, direct=True),
        approved=args.candidate_text, platform=args.platform,
        command_trace=args.command_trace, max_actions=args.max_actions, min_actions=args.min_actions,
        fixture_anchors=args.fixture_anchor, ios_app_tree=args.ios_app_tree,
    ))
    report["ok"] = True


def _message(args: argparse.Namespace) -> dict[str, Any]:
    message: dict[str, Any] = {"op": args.queue_op}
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
    return message
