"""Track ordinary desktop navigation by visible control, independent of harness refs."""
from hashlib import sha256
import json
from pathlib import Path
import re


CONTROL = re.compile(r'^\s*-\s+(button|tab|link|option|menuitem|combobox|menuitemradio|radio|checkbox) "([^"]+)"[^\n]*?\[ref=(e\d+)\]')
NAVIGATION_GLYPH = re.compile(
    r'^\s*- (button) \[icon=(plus|chevron-left|chevron-right|history|panel-left|list-filter)\][^\n]*?\[ref=(e\d+)\]')
# Follow in-app navigation in the disposable fixture. External and system integrations have separate fixtures.
EXTERNAL_OR_SYSTEM = re.compile(
    r"\b(?:terminal|shell|command palette|developer tools|execute|script|sudo|permissions?|"
    r"secrets?|credentials?|tokens?|password|account|billing|sign in|log in|connect|authorize|"
    r"browser|external|download|upload|install|publish|push|deploy|delete|archive|share|invite|"
    r"send|purchase|subscribe|quit|open in|reveal in|finder|choose file|browse)\b|://", re.I)
FIXTURE_LINK = re.compile(r"Home|conductor-fixture|fixture-target|fixture-workspace|Chat(?: \d+)?|History|Files|Changes", re.I)


def screen(snapshot):
    controls = {}
    counts = {}
    landmarks = []
    for line in snapshot.splitlines():
        if re.match(r'^\s*- (heading|dialog|tablist)\b', line):
            landmarks.append(re.sub(r'\s*\[ref=e\d+\]', '', line.strip()))
        if re.match(r'^\s*- (menu|menuitem|dialog|listbox)\b', line):
            controls["escape"] = "press Escape"
        match = CONTROL.match(line) or NAVIGATION_GLYPH.match(line)
        if not match or '[disabled]' in line:
            continue
        role, label, ref = match.groups()
        if EXTERNAL_OR_SYSTEM.search(label) or (role == "link" and not FIXTURE_LINK.fullmatch(label)):
            continue
        name = f"{role} {label} icon" if match.re is NAVIGATION_GLYPH else f"{role} {label}"
        flags = re.findall(r"\[(?:selected|pressed|checked|expanded)(?:=[^\]]+)?\]", line)
        if flags:
            landmarks.append(name + " " + " ".join(flags))
        counts[name] = counts.get(name, 0) + 1
        controls[ref] = name if counts[name] == 1 else f"{name} #{counts[name]}"
    identity = json.dumps([landmarks, sorted(controls.values())], ensure_ascii=False)
    return sha256(identity.encode()).hexdigest()[:24], controls


def read_coverage(path):
    if not Path(path).exists():
        return {}
    data = json.loads(Path(path).read_text())
    if data["schema"] != "desktop-discovery/1":
        raise ValueError("Unexpected desktop coverage format")
    return data["screens"]


def save_coverage(path, screens, source_runs=(), *, routes=None, commands=()):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    index = {"schema": "desktop-discovery/1", "screens": screens, "sourceRuns": sorted(source_runs),
             "routes": routes or {}, "commands": sorted(commands)}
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
    steps = [(a["screen"], a["target"], a["nextScreen"]) for a in actions if "nextScreen" in a]
    fresh = {(state, name, target) for state, name, target in steps
             if target not in screens.get(state, {}).get(name, {})}
    summary = {"newTransitions": len(fresh), "repeatedTransitions": len(steps) - len(fresh)}
    if steps:
        key = sha256(json.dumps(steps, separators=(",", ":")).encode()).hexdigest()
        summary["route"] = key
        if key in routes:
            summary["previousRecording"] = routes[key]
        else:
            routes[key] = recording
    return summary
