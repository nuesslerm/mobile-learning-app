"""What the command groups share: the flags of a device, the harness they open, and the planner they ask."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from typing import Any

from ..domain.interaction import DriverError
from ..infrastructure.driver import IOS_DRIVERS, HarnessDriver
from ..infrastructure.planner import InvalidDecision, choose_tap

PLATFORMS = ["browser", "ios", "android"]
Report = dict[str, Any]
# argparse names no public class for what add_subparsers returns.
Verbs = Any


def device_flags() -> argparse.ArgumentParser:
    flags = argparse.ArgumentParser(add_help=False)
    flags.add_argument("--platform", required=True, choices=PLATFORMS)
    flags.add_argument("--device")
    flags.add_argument("--ios-driver", choices=IOS_DRIVERS)
    flags.add_argument("--open")
    flags.add_argument("--validate", type=Path)
    return flags


def store_flags() -> argparse.ArgumentParser:
    flags = argparse.ArgumentParser(add_help=False)
    flags.add_argument("--store", required=True, type=Path)
    flags.add_argument("--fixture", required=True)
    return flags


def open_driver(args: argparse.Namespace) -> Any:
    return HarnessDriver.connect(args.wf, args.platform, device=args.device, ios_driver=args.ios_driver)


def write_json(out: Path, document: Any) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")


def planner_choice(goal: str, choices: list[str], *, direct: bool = False) -> Any:
    key = os.environ.get("MINIMAX_API_KEY")
    if not key:
        raise DriverError("planner", "MINIMAX_API_KEY is required for exploration")
    try:
        return choose_tap(goal, choices, key, direct=direct)
    except (InvalidDecision, RuntimeError) as error:
        raise DriverError("planner", str(error)) from error
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        raise DriverError("planner", f"could not read a text decision ({type(error).__name__})") from error
