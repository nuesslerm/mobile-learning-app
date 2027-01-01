"""`wf ui chart`: what the app's source says about its screens, with no device."""

import argparse
import json
from pathlib import Path
import sqlite3
from uuid import uuid4

from ..application import navigation_contracts
from ..infrastructure import analysis
from ..infrastructure.action_priority import rank_map
from ..infrastructure.dataset import Dataset, run_request
from ..infrastructure.driver import HarnessDriver
from ..infrastructure.navigation_priority import evidence, rank
from .command import Report, Verbs, write_json


def add(verbs: Verbs) -> None:
    source = argparse.ArgumentParser(add_help=False)
    source.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[3])
    source.add_argument("--app", type=Path, default=Path("frontend/mla-tamagui"))
    listed = verbs.add_parser("chart", parents=[source], help="List the app's screens, ranked")
    listed.set_defaults(run=_screens, schema="ui-screens/1")
    listed.add_argument("--out", type=Path, help="Write the list to this JSON file")
    listed.add_argument("--states", type=int, metavar="N", help="List only the N highest-ranked states beside the base views")
    listed.add_argument("--exclude", type=Path, default=analysis.EXCLUDED, help="What to leave out, each entry with its reason")
    source_map = verbs.add_parser("chart map", parents=[source], help="Extract a source-only interaction inventory")
    source_map.set_defaults(run=_map, schema="fuzzer-interaction-map/1")
    source_map.add_argument("--out", type=Path, help="Write the full map to this JSON file")
    source_map.add_argument("--rank-against", type=Path, metavar="SQLITE",
                            help="Rank static actions using a saved crawl database")
    source_map.add_argument("--changed", action="append", default=[], help="Prioritize this repository-relative file")
    contracts = verbs.add_parser("chart contracts", help="Plan and verify source-derived navigation checks")
    contracts.set_defaults(run=_contracts, schema="fuzzer-navigation-contracts/1", problem=_contracts_problem)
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


def _screens(args: argparse.Namespace, report: Report) -> None:
    excluded = json.loads(args.exclude.read_text(encoding="utf-8"))
    screens = analysis.screens(analysis.interaction_map(args.root, args.app), excluded, args.states)
    if args.out:
        write_json(args.out, screens)
        report.update(out=str(args.out.resolve()), counts=screens["counts"])
    else:
        report.update(screens)
    report["ok"] = True


def _map(args: argparse.Namespace, report: Report) -> None:
    mapping = analysis.interaction_map(args.root, args.app)
    if args.changed and args.rank_against is None:
        raise ValueError("--changed requires --rank-against")
    if args.rank_against is not None:
        try:
            mapping["priorities"] = rank_map(mapping, args.rank_against, set(args.changed))
        except sqlite3.Error as error:
            raise ValueError(f"Could not read the ranking dataset: {error}") from error
    if args.out:
        write_json(args.out, mapping)
        report.update(out=str(args.out.resolve()), routes=len(mapping["routes"]), interactions=len(mapping["interactions"]))
    else:
        report.update(mapping)
    report["ok"] = True


def _contracts_problem(args: argparse.Namespace) -> str | None:
    if bool(args.verify) != bool(args.reset):
        return "--verify and --reset must be supplied together"
    if bool(args.record_to) != bool(args.crawl_id) or (args.record_to and not args.verify):
        return "--record-to and --crawl-id must be supplied together with --verify"
    if (args.task_route or args.changed or args.limit is not None) and not args.rank_against:
        return "--task-route, --changed and --limit require --rank-against"
    if args.rank_against and args.verify:
        return "Rank and verify in separate invocations"
    return None


def _contracts(args: argparse.Namespace, report: Report) -> None:
    planned = analysis.plan(json.loads(args.map.read_text(encoding="utf-8")))
    if args.verify:
        _verify(args, planned, report)
    else:
        report.update(planned, ok=True)
        if args.rank_against:
            try:
                report["rankedChecks"] = rank(planned, args.rank_against, task_routes=args.task_route,
                                              changed=args.changed, limit=args.limit)
            except sqlite3.Error as error:
                raise ValueError(f"Could not read the ranking dataset: {error}") from error
    if args.out:
        write_json(args.out, report)
        if not args.verify:
            ranked = len(report.get("rankedChecks", []))
            schema = report["schema"]
            report.clear()
            report.update(schema=schema, ok=True, out=str(args.out.resolve()), checks=len(planned["checks"]),
                          risks=len(planned["risks"]), rankedChecks=ranked)


def _verify(args: argparse.Namespace, planned: Report, report: Report) -> None:
    case = next((item for item in planned["checks"] if item["id"] == args.verify), None)
    if case is None:
        raise ValueError(f"Unknown navigation contract {args.verify}")
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with HarnessDriver.connect(args.wf, "browser", device=args.device) as driver:
        checked = navigation_contracts.verify_sidebar_child(driver, case, args.reset, args.screenshots)
    report.update(verification=checked, ok=checked["passed"])
    if not args.record_to:
        return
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
