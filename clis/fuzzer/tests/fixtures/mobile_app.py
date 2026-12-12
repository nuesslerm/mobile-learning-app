"""Crawl the exported app in disposable browser sessions with local fixtures."""

import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import re
import subprocess
from threading import Thread
from time import monotonic_ns, time
from urllib.parse import urlsplit

from fuzzer import coverage, crawl
from fuzzer.driver import HarnessDriver
from fuzzer.paths import PathStore
from fuzzer.tests.fixtures.onboarding import Onboarding

SEEDS = {"library": "", "tamil": "tamil", "settings": "settings",
         "coding-agent": "coding-agent", "dashboards": "dashboards",
         "editor": "leetcode/two-sum", "handwriting": "tamil/alphabet", "gestures": ""}
EXCLUDE = ["Delete account", "Delete", "Discard", "Sign out", "Log out", "Remove",
           "Run (remote)", "Submit to LeetCode", "Sign in with GitHub", "Sign in with Google",
           "GitHub", "Terms of service", "Privacy policy", "Open in browser", "Open the agent. Agent idle"]
DYNAMIC = [(r"leetcode/[^/]+", "leetcode/[id].html"), (r"dashboards/tests/[^/]+", "dashboards/tests/[id].html")]
FIXTURE_SCRIPT = """<script>
document.addEventListener('click', event => {
  const link = event.target?.closest?.('a[href]');
  if (link && (link.origin !== location.origin || link.target === '_blank')) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }
}, true);
window.open = () => null;
function recordFixtureRoute() {
  let marker = document.getElementById('fuzzer-fixture-route');
  if (!marker) {
    marker = document.createElement('span');
    marker.id = marker.dataset.testid = 'fuzzer-fixture-route';
    marker.setAttribute('aria-hidden', 'true');
    marker.style.cssText = 'position:fixed;inset:0 auto auto 0;width:1px;height:1px;opacity:.01;pointer-events:none;overflow:hidden';
    document.body.appendChild(marker);
  }
  marker.setAttribute('aria-label', location.pathname);
}
addEventListener('DOMContentLoaded', recordFixtureRoute);
addEventListener('popstate', recordFixtureRoute);
for (const name of ['pushState', 'replaceState']) {
  const original = history[name];
  history[name] = function (...args) {
    const result = original.apply(this, args);
    recordFixtureRoute();
    return result;
  };
}
</script>"""


class AppFixture(Onboarding):
    def end_headers(self):
        self.send_header("Content-Security-Policy",
                         "connect-src 'self' https://cdn.jsdelivr.net; form-action 'self'; object-src 'none'; frame-src 'self' blob: data:")
        super().end_headers()

    def do_GET(self):
        url = urlsplit(self.path)
        if url.path.startswith("/fixture/reset/"):
            seed = url.path.removeprefix("/fixture/reset/")
            if seed not in SEEDS:
                self.send_error(404)
                return
            self.send_response(303)
            self.send_header("Clear-Site-Data", '"storage"')
            self.send_header("Cache-Control", "no-store")
            self.send_header("Location", f"/mla-tamagui/{SEEDS[seed]}?{url.query}")
            self.end_headers()
            return
        if not url.path.startswith("/mla-tamagui/"):
            super().do_GET()
            return
        export = Path(self.directory)
        path = url.path.removeprefix("/mla-tamagui/")
        if not (export / path).resolve().is_relative_to(export):
            self.send_error(404)
            return
        if (export / path).is_file() and not path.endswith(".html"):
            self.path = "/" + path
            SimpleHTTPRequestHandler.do_GET(self)
            return
        candidates = [export / (path + ".html"), export / path / "index.html"]
        candidates.extend(export / target for pattern, target in DYNAMIC if re.fullmatch(pattern, path))
        page = next((candidate for candidate in candidates if candidate.is_file()), None)
        if page is None:
            self.send_error(404)
            return
        data = page.read_text().replace("</body>", FIXTURE_SCRIPT + "</body>").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

class FixtureBrowser(HarnessDriver):
    def open(self, url):
        super().open(f"{url}?reset={monotonic_ns()}")
        if url.endswith("/fixture/reset/editor"):
            self.assert_visible("id", "^EditorSettingsButton$")
            if self.element("id", "^EditorAction-Done$"):
                self.tap("id", "^EditorAction-Done$")

    def observe_for_path(self):
        observation = super().observe_for_path()
        observation["route"] = next((row["label"] for row in observation["dom"]
                                     if row.get("id") == "fuzzer-fixture-route"), None)
        return observation


def replay_target(graph, traversal):
    if traversal == "dfs":
        routes = (entry["route"] for actions in graph["screens"].values()
                  for outcomes in actions.values() for entry in outcomes.values())
        route = max((route for route in routes
                     if route[-1]["nextScreen"] not in {step["screen"] for step in route}),
                    key=len, default=[])
        return (route[-1]["nextScreen"] if route else graph["start"]), route
    destination, _, _ = max(coverage.walks(graph["screens"], graph["start"], {}), key=lambda row: len(row[1]))
    return destination, None


def gesture_actions():
    return [
        *({"verb": "swipe", "strategy": "id", "selector": "AgentMascot", "to": target, "duration": 950}
          for target in ([5, 58], [43, 97], [96, 42])),
        {"verb": "swipe", "strategy": "id", "selector": "AgentLayerHandle", "to": [50, 55], "duration": 650},
        {"verb": "swipe", "strategy": "id", "selector": "skin-home-actionsHandle", "to": [50, 96]},
        *({"verb": "scroll", "from": start, "to": end}
          for start, end in (([280, 220], [85, 220]), ([85, 220], [280, 220]))),
    ]


def run(args, base):
    store = PathStore(args.store.resolve())
    store.directory.mkdir(parents=True, exist_ok=True)
    fixture = {
        "id": args.seed, "reset": f"{base}/fixture/reset/{args.seed}",
        "discoverVisible": True, "excludeLabels": EXCLUDE, "screenshots": True, "settleMs": 100,
        "actions": [{"verb": "scroll", "from": [210, start], "to": [210, end]}
                    for start, end in [(680, 330), (330, 680)]],
    }
    graph_path = crawl.graph_path(store.directory, fixture, "browser", args.build)
    gestures = args.gestures
    if gestures is None:
        if graph_path.is_file():
            saved = json.loads(graph_path.read_text())
            gestures = any(action["verb"] == "swipe" for action in saved.get("declaredActions", saved["actions"]).values())
        else:
            gestures = args.traversal == "dfs"
    if gestures or args.seed == "gestures":
        fixture["actions"] += gesture_actions()
    if args.seed == "gestures":
        fixture["discoverVisible"] = False
        fixture["actions"] += [
            {"verb": "tap-on", "strategy": "id", "selector": selector}
            for selector in ("AgentMascot", "HomeTab-agents")
        ]
        fixture["actions"].append({"verb": "tap-on", "strategy": "text", "selector": "Agent list options"})
    (store.directory / "catalog.json").write_text(json.dumps({"fixtures": [fixture]}, indent=2))
    device = f"mobile-crawl-{store.directory.name}"
    driver = FixtureBrowser(args.wf, "browser", device)
    options = dict(platform="browser", build=args.build, budget=args.max_actions, traversal=args.traversal)
    start = int(time() * 1000)
    report = {}
    subprocess.run([args.wf, "browser", "start-device", "--device", device, "--screen-size", "iphone-15-pro",
                    "--color-scheme", args.color_scheme], check=True)
    try:
        driver._run("start-recording", str(store.directory / f"crawl-{start}.mp4"))
        try:
            report.update(crawl.run(driver, store, fixture, **options))
            if not report.get("stopReason"):
                graph = json.loads(Path(report["graph"]).read_text())
                destination, route = replay_target(graph, args.traversal)
                if route is not None:
                    report["deepestFlow"] = route
                report["replay"] = crawl.run(driver, store, fixture, destination=destination, replay_route=route, **options)
            report["verdict"] = "fail" if report.get("stopReason") or report["coverage"]["blocked"] else "pass"
        finally:
            report["recordings"] = driver._run("stop-recording")["files"]
    except Exception as error:
        report.update(verdict="error", error=str(error))
        raise
    finally:
        finish = int(time() * 1000)
        passed = report.get("verdict") == "pass"
        report.update(schema=1, platform="browser", script=f"app-crawl-{args.seed}",
                      recordDir=str(store.directory), sha=args.build, startedMs=start,
                      finishedMs=finish, durationS=(finish - start) / 1000, exitCode=0 if passed else 1)
        (store.directory / "report.json").write_text(json.dumps(report, indent=2))
        driver._run("stop-device")
    print(json.dumps(report))
    return report["exitCode"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--wf", required=True, type=Path)
    parser.add_argument("--export", required=True, type=Path)
    parser.add_argument("--store", required=True, type=Path)
    parser.add_argument("--build", required=True)
    parser.add_argument("--seed", required=True, choices=SEEDS)
    parser.add_argument("--color-scheme", default="light", choices=["light", "dark"])
    parser.add_argument("--max-actions", type=int, default=80)
    parser.add_argument("--traversal", choices=["bfs", "dfs"], default="bfs")
    parser.add_argument("--gestures", action=argparse.BooleanOptionalAction,
                        help="Include browser drags, sheet swipes, and horizontal scrolls (default for fresh DFS graphs)")
    parser.add_argument("--port", type=int, default=18131)
    args = parser.parse_args()
    args.wf = args.wf.resolve()
    with ThreadingHTTPServer(("127.0.0.1", args.port),
                             partial(AppFixture, export=args.export.resolve(), populated=False)) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            return run(args, f"http://127.0.0.1:{server.server_port}")
        finally:
            server.shutdown()


if __name__ == "__main__":
    raise SystemExit(main())
