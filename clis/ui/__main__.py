"""`wf ui`: what the app's screens are (chart), which of them a walk reaches (crawl), and how they take input (fuzz)."""

import argparse
import json
from pathlib import Path
import sys
from typing import NoReturn

from .api import chart, crawl, fuzz
from .api.command import Report
from .application import replay as replay_flow
from .domain.interaction import DriverError
from .infrastructure.code_checks import check


SCHEMA = "fuzzer-probe/1"
GROUPS = {"chart": chart, "crawl": crawl, "fuzz": fuzz}


class Parser(argparse.ArgumentParser):
    def error(self, message: str) -> NoReturn:
        print(json.dumps({"schema": SCHEMA, "ok": False, "error": message}))
        self.exit(2)


def _check_code(_args: argparse.Namespace, report: Report) -> None:
    report.update(check(Path(__file__).resolve().parents[2]))


def _parse(words: list[str]) -> argparse.Namespace:
    parser = Parser(prog="wf ui")
    parser.add_argument("--wf", required=True, help=argparse.SUPPRESS)
    verbs = parser.add_subparsers(dest="verb", required=True)
    for group in GROUPS.values():
        group.add(verbs)
    code = verbs.add_parser("check-code", help="Check analyzer types, Python annotations and types, and layer boundaries")
    code.set_defaults(run=_check_code, schema="fuzzer-check-code/1")
    # A verb is a group and a word of it ("chart map"); `chart` and `crawl` alone are verbs too.
    flags, verb = words[:2], words[2:4]
    if len(verb) == 2 and verb[0] in GROUPS and not verb[1].startswith("-"):
        words = [*flags, " ".join(verb), *words[4:]]
    args = parser.parse_args(words)
    problem = args.problem(args) if "problem" in args else None
    if problem:
        parser.error(problem)
    return args


def main() -> int:
    args = _parse(sys.argv[1:])
    report: Report = {"schema": args.schema}
    if hasattr(args, "platform"):
        report["platform"] = args.platform
    try:
        ended = args.run(args, report)
        if ended is not None:
            return ended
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
