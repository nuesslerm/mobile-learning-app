"""wf entry point for checking the fuzzer driver against a fixture."""

import argparse
import json
import sys

from .driver import DriverError, HarnessDriver


SCHEMA = "fuzzer-probe/1"


class Parser(argparse.ArgumentParser):
    def error(self, message):
        print(json.dumps({"schema": SCHEMA, "ok": False, "error": message}))
        self.exit(2)


def main():
    parser = Parser(prog="wf fuzzer")
    parser.add_argument("--wf", required=True, help=argparse.SUPPRESS)
    parser.add_argument("verb", choices=["probe"])
    parser.add_argument("--platform", required=True, choices=["browser", "ios", "android"])
    parser.add_argument("--device")
    parser.add_argument("--ios-driver", choices=["appium", "idb"])
    parser.add_argument("--open")
    selectors = parser.add_mutually_exclusive_group()
    selectors.add_argument("--tap-id")
    selectors.add_argument("--tap-text")
    args = parser.parse_args()
    report = {"schema": SCHEMA, "platform": args.platform}
    try:
        with HarnessDriver.connect(
            args.wf, args.platform, device=args.device, ios_driver=args.ios_driver
        ) as driver:
            if args.open:
                driver.open(args.open)
            report["before"] = driver.observe()
            if args.tap_id is not None:
                driver.tap("id", args.tap_id)
            elif args.tap_text is not None:
                driver.tap("text", args.tap_text)
            if args.tap_id is not None or args.tap_text is not None:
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
