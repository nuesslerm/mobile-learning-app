"""wf entry point for checking the fuzzer driver against a fixture."""

import argparse
import json
import os
import subprocess
import sys

from .driver import DriverError, HarnessDriver, literal_selector, visible_labels
from .planner import InvalidDecision, choose_tap


SCHEMA = "fuzzer-probe/1"


class Parser(argparse.ArgumentParser):
    def error(self, message):
        print(json.dumps({"schema": SCHEMA, "ok": False, "error": message}))
        self.exit(2)


def main():
    parser = Parser(prog="wf fuzzer")
    parser.add_argument("--wf", required=True, help=argparse.SUPPRESS)
    parser.add_argument("verb", choices=["probe", "explore"])
    parser.add_argument("--platform", required=True, choices=["browser", "ios", "android"])
    parser.add_argument("--device")
    parser.add_argument("--ios-driver", choices=["appium", "idb"])
    parser.add_argument("--open")
    parser.add_argument("--goal")
    parser.add_argument("--candidate-text", action="append", default=[])
    selectors = parser.add_mutually_exclusive_group()
    selectors.add_argument("--tap-id")
    selectors.add_argument("--tap-text")
    args = parser.parse_args()
    if args.verb == "explore":
        if not args.goal or not args.candidate_text or args.tap_id is not None or args.tap_text is not None:
            parser.error("explore requires --goal and at least one --candidate-text")
    elif args.goal is not None or args.candidate_text:
        parser.error("--goal and --candidate-text require explore")
    report = {"schema": f"fuzzer-{args.verb}/1", "platform": args.platform}
    try:
        with HarnessDriver.connect(
            args.wf, args.platform, device=args.device, ios_driver=args.ios_driver
        ) as driver:
            if args.open:
                driver.open(args.open)
            report["before"] = driver.observe()
            if args.verb == "explore":
                offered = visible_labels(report["before"])
                choices = [label for label in dict.fromkeys(args.candidate_text) if label in offered]
                if not choices:
                    raise DriverError("planner", "none of the approved controls are visible")
                key = os.environ.get("MINIMAX_API_KEY")
                if not key:
                    raise DriverError("planner", "MINIMAX_API_KEY is required for exploration")
                try:
                    choice = choose_tap(args.goal, choices, key)
                except (InvalidDecision, RuntimeError) as error:
                    raise DriverError("planner", str(error)) from error
                except (OSError, ValueError, subprocess.SubprocessError) as error:
                    raise DriverError("planner", f"could not read a text decision ({type(error).__name__})") from error
                driver.tap("text", literal_selector(choice))
                report["action"] = {"verb": "tap-on", "text": choice}
            elif args.tap_id is not None:
                driver.tap("id", args.tap_id)
            elif args.tap_text is not None:
                driver.tap("text", args.tap_text)
            if args.verb == "explore" or args.tap_id is not None or args.tap_text is not None:
                report["after"] = driver.observe()
        report["ok"] = True
    except DriverError as error:
        report.update(ok=False, error=str(error), verb=error.verb, evidence=error.evidence)
        if isinstance(error.__cause__, DriverError):
            report["cleanupError"] = str(error.__cause__)
    print(json.dumps(report))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
