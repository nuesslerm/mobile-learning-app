"""wf entry point for checking the fuzzer driver against a fixture."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

from .driver import DriverError, HarnessDriver, literal_selector, visible_labels
from .planner import InvalidDecision, choose_tap
from . import feature_test, path_flow, replay as replay_flow
from .paths import PathStore
from .validators import Validation


SCHEMA = "fuzzer-probe/1"


class Parser(argparse.ArgumentParser):
    def error(self, message):
        print(json.dumps({"schema": SCHEMA, "ok": False, "error": message}))
        self.exit(2)


def _parse():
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
    args = parser.parse_args()
    if args.verb == "test" and args.validate is not None:
        parser.error("test reads each completion plan from the feature catalog")
    return args


def _planner_choice(goal, choices):
    key = os.environ.get("MINIMAX_API_KEY")
    if not key:
        raise DriverError("planner", "MINIMAX_API_KEY is required for exploration")
    try:
        return choose_tap(goal, choices, key)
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


def main():
    args = _parse()
    report = {"schema": f"fuzzer-{args.verb}/1", "platform": args.platform}
    def open_driver():
        return HarnessDriver.connect(args.wf, args.platform, device=args.device, ios_driver=args.ios_driver)

    try:
        if args.verb == "test":
            report.update(feature_test.run_cases(
                open_driver, PathStore(args.store), catalog=args.catalog,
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
