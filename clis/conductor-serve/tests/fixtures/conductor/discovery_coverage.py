"""Track ordinary desktop navigation by visible control, independent of harness refs."""
from hashlib import sha256
import json
from pathlib import Path
import re


QUOTED_NAME = r'("(?:\\.|[^"\\])*")'
CONTROL_ATTRIBUTES = r'((?: \[[^\]\n]+\])*) \[ref=(e\d+)\]'
CONTROL = re.compile(
    r'^\s*-\s+(button|tab|link|option|menuitem|combobox|menuitemradio|menuitemcheckbox|radio|checkbox|switch) '
    + QUOTED_NAME + CONTROL_ATTRIBUTES)
NAVIGATION_GLYPH = re.compile(
    r'^\s*- (button) \[icon=(plus|chevron-left|chevron-right|history|panel-left|list-filter)\]' + CONTROL_ATTRIBUTES)
NAMED_PANEL = re.compile(r'^\s*- (main|navigation|region|tabpanel) ' + QUOTED_NAME)
# Follow in-app navigation in the disposable fixture. External and system integrations have separate fixtures.
EXTERNAL_OR_SYSTEM = re.compile(
    r"\b(?:terminal|shell|command palette|developer tools|execute|script|sudo|permissions?|"
    r"secrets?|credentials?|tokens?|password|account|billing|sign in|log in|connect|authorize|"
    r"browser|external|download|upload|install|publish|push|deploy|delete|archive|share|invite|"
    r"send|purchase|subscribe|quit|open in|open system settings|reveal in|finder|choose file|browse|add sound|"
    r"(?:add|open|clone|import) (?:github )?(?:project|repository))\b|://", re.I)
FIXTURE_LINK = re.compile(r"Home|conductor-fixture|fixture-target|fixture-workspace|Chat(?: \d+)?|History|Files|Changes", re.I)


def screen(snapshot):
    controls = {}
    counts = {}
    landmarks = []
    expanded_picker = False
    for line in snapshot.splitlines():
        named_panel = NAMED_PANEL.match(line)
        if named_panel:
            landmarks.append(f"{named_panel[1]} {json.loads(named_panel[2])}")
        if re.match(r'^\s*- (heading|dialog|tablist)\b', line):
            landmark = re.sub(r'("(?:\\.|[^"\\])*")|\s+\[(?:active|ref=e\d+)\]',
                              lambda match: match[1] or "", line.strip())
            landmarks.append(landmark)
        if re.match(r'^\s*- (menu|menuitem|dialog|listbox)\b', line):
            controls["escape"] = "press Escape"
        match = CONTROL.match(line) or NAVIGATION_GLYPH.match(line)
        if not match or '[disabled]' in match[3]:
            continue
        role, label, attributes, ref = match.groups()
        if match.re is CONTROL:
            label = json.loads(label)
        if EXTERNAL_OR_SYSTEM.search(label) or (role == "link" and not FIXTURE_LINK.fullmatch(label)):
            continue
        name = f"{role} {label} icon" if match.re is NAVIGATION_GLYPH else f"{role} {label}"
        flags = re.findall(r"\[(?:selected|pressed|checked|expanded)(?:=[^\]]+)?\]", attributes)
        counts[name] = counts.get(name, 0) + 1
        if "[covered]" in attributes:
            continue
        if role == "combobox" and "[expanded=true]" in flags:
            expanded_picker = True
        if flags:
            landmarks.append(name + " " + " ".join(flags))
        controls[ref] = name if counts[name] == 1 else f"{name} #{counts[name]}"
    if expanded_picker:
        options = {ref: name for ref, name in controls.items() if name.startswith("option ")}
        if options:
            controls = {**options, "escape": "press Escape"}
    identity = json.dumps([landmarks, sorted(controls.values())], ensure_ascii=False)
    return sha256(identity.encode()).hexdigest()[:24], controls


def read_index(path):
    if not Path(path).exists():
        return {"screens": {}}
    data = json.loads(Path(path).read_text())
    if data["schema"] != "desktop-discovery/1":
        raise ValueError("Unexpected desktop coverage format")
    return data


def read_coverage(path):
    return read_index(path)["screens"]


def save_coverage(path, screens, source_runs=(), *, routes=None, commands=(), captures=None, checkpoints=None):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    index = {"schema": "desktop-discovery/1", "screens": screens, "sourceRuns": sorted(source_runs),
             "routes": routes or {}, "commands": sorted(commands), "captures": captures or {}}
    if checkpoints:
        index["checkpoints"] = checkpoints
    temporary.write_text(json.dumps(index, sort_keys=True))
    temporary.replace(path)


def observe(screens, state, controls):
    actions = screens.setdefault(state, {})
    for name in controls.values():
        actions.setdefault(name, {})
    return actions


def route_to_frontier(screens, state, repeats):
    queue = [(state, None)]
    seen = {state}
    for current, first in queue:
        for name, outcomes in screens.get(current, {}).items():
            if repeats.get((current, name), 0) >= 2:
                continue
            if not outcomes:
                return first or name
            for target in outcomes:
                if target not in seen:
                    queue.append((target, first or name))
                    seen.add(target)
    return None


def merge_coverage(screens, other):
    for state, actions in other.items():
        known = screens.setdefault(state, {})
        for name, outcomes in actions.items():
            previous = known.setdefault(name, {})
            for target, recording in outcomes.items():
                previous.setdefault(target, recording)


def summarize_route(actions, screens, routes, recording):
    steps = [(a["screen"], a["target"], a["nextScreen"]) for a in actions if "nextScreen" in a and not a.get("stillLoading")]
    fresh = {(state, name, target) for state, name, target in steps
             if target not in screens.get(state, {}).get(name, {})}
    summary = {"newTransitions": len(fresh), "repeatedTransitions": len(steps) - len(fresh)}
    if actions and actions[-1].get("stillLoading"):
        summary["pendingNavigation"] = {"screen": actions[-1]["screen"], "target": actions[-1]["target"]}
    elif steps:
        key = sha256(json.dumps(steps, separators=(",", ":")).encode()).hexdigest()
        summary["route"] = key
        if key in routes:
            summary["previousRecording"] = routes[key]
        else:
            routes[key] = recording
    return summary


def compare_sessions(root, expected_seeds):
    seeds, flows = {}, {}
    sessions = [(path.parent, json.loads(path.read_text())) for path in sorted(root.glob("*/session.json"))]
    current_attempts = {segment["attempt"] for _, session in sessions for segment in session["segments"]}
    prior_routes, prior_captures = {}, {}
    for directory, session in sessions:
        state = session["seed"]["state"]
        if state in seeds or state not in expected_seeds:
            raise ValueError(f"Unexpected or repeated discovery seed: {state}")
        index = read_index(directory / "coverage.json")
        screens = index["screens"]
        for route, original in index.get("routes", {}).items():
            if original["attempt"] not in current_attempts:
                prior_routes.setdefault(route, original)
                if digest := original.get("contentHash"):
                    prior_captures.setdefault((route, digest), original)
        for route, variants in index.get("captures", {}).items():
            for digest, original in variants.items():
                if original["attempt"] not in current_attempts:
                    prior_captures.setdefault((route, digest), original)
                    prior_routes.setdefault(route, original)
        segments = session["segments"]
        verified = [s for s in segments if "error" not in s and "recordingError" not in s]
        seeds[state] = {
            "stop": session.get("stop", "incomplete"),
            "segments": len(segments),
            "verifiedInputs": sum(segment.get("verifiedInputs", segment.get("newTransitions", 0) + segment.get("repeatedTransitions", 0))
                                  for segment in verified),
            "newTransitions": sum(segment.get("newTransitions", 0) for segment in verified),
            "untriedControls": sum(not outcomes for actions in screens.values() for outcomes in actions.values()),
            "newCommands": sorted({cmd for segment in verified for cmd in segment.get("newCommands", [])}),
            "exhaustedScreens": [],
            "deferredScreens": [],
            "unclassifiedAttempts": [],
        }
        for segment in segments:
            recording = {"seed": state, "run": session["run"], "artifact": segment["artifact"],
                         "attempt": segment["attempt"], "cassette": segment.get("cassette")}
            recording.update({key: segment[key] for key in ("video", "trace", "decisions") if key in segment})
            if "error" in segment or "recordingError" in segment:
                seeds[state]["unclassifiedAttempts"].append(recording)
                continue
            deferred = segment.get("deferredStartingScreen")
            if (deferred in screens and segment.get("stop") == "reset" and segment.get("contentHash")
                    and not segment.get("route")):
                seeds[state]["deferredScreens"].append({
                    **recording, "screen": deferred,
                    "untriedControls": [name for name, outcomes in screens[deferred].items() if not outcomes],
                })
                continue
            screen = segment.get("exhaustedStartingScreen")
            if (screen in screens and segment.get("stop") == "reset" and segment.get("contentHash")
                    and not segment.get("route")):
                seeds[state]["exhaustedScreens"].append({
                    **recording, "screen": screen, "recordedActions": screens[screen],
                })
                continue
            if not segment.get("route") or not segment.get("contentHash"):
                if "pendingNavigation" in segment:
                    recording["pendingNavigation"] = segment["pendingNavigation"]
                seeds[state]["unclassifiedAttempts"].append(recording)
                continue
            routes = flows.setdefault(session["flow"], {})
            captures = routes.setdefault(segment["route"], {})
            attempts = captures.setdefault(segment["contentHash"], [])
            for key in ("previousRecording", "previousCapture"):
                if key in segment:
                    recording[key] = segment[key]
            attempts.append(recording)
    totals = {}
    for flow in sorted({session["flow"] for _, session in sessions}):
        routes = flows.get(flow, {})
        variants = [(route, digest) for route, captures in routes.items() for digest in captures]
        totals[flow] = {
            "distinctRoutes": len(routes), "newRoutes": len(routes.keys() - prior_routes.keys()),
            "distinctRouteCaptures": len(variants), "newRouteCaptures": len(set(variants) - prior_captures.keys()),
        }
        for route, digest in variants:
            for recording in routes[route][digest]:
                if route in prior_routes:
                    recording.setdefault("previousRecording", prior_routes[route])
                if (route, digest) in prior_captures:
                    recording.setdefault("previousCapture", prior_captures[route, digest])
    return {"seeds": seeds, "missingSeeds": sorted(set(expected_seeds) - seeds.keys()), "flows": flows, "flowTotals": totals}


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description="Compare routes and verified cassette content across discovery seeds.")
    parser.add_argument("directory", type=Path)
    parser.add_argument("seeds", nargs="+")
    args = parser.parse_args()
    comparison = compare_sessions(args.directory, args.seeds)
    print(json.dumps(comparison, indent=2))
    if comparison["missingSeeds"] or any(s["stop"] == "incomplete" for s in comparison["seeds"].values()):
        raise SystemExit(1)
