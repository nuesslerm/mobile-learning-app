"""Run the mobile web export against resettable, loopback-only T3 fixtures."""

import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import subprocess
from threading import Thread
from urllib.parse import parse_qs, urlsplit

_HOST = {"name": "Fixture desktop", "os": "darwin"}


class Onboarding(SimpleHTTPRequestHandler):
    def __init__(self, *args, export, populated):
        self.api = dict(API)
        if populated:
            self.api["/api/mobile/home"] = {"host": _HOST, "worktreeCount": 1}
            self.api["/api/mobile/workspaces"] = {
                "host": _HOST, "repo": "Fixture repository",
                "checkouts": [{"id": "sandbox", "name": "Sandbox workspace", "branch": "main", "main": True}],
            }
        super().__init__(*args, directory=str(export))

    def json(self, body, status=200):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        path = urlsplit(self.path).path
        if path == "/fixture/reset":
            self.send_response(303)
            self.send_header("Clear-Site-Data", '"storage"')
            self.send_header("Location", "/mla-tamagui/coding-agent")
            self.end_headers()
        elif path == "/.well-known/t3/environment":
            self.json({"environmentId": "fixture-onboarding"})
        elif path in self.api:
            self.json(self.api[path])
        elif path.startswith("/mla-tamagui/"):
            self.path = self.path.removeprefix("/mla-tamagui")
            if path == "/mla-tamagui/coding-agent":
                self.path = "/coding-agent/index.html"
            super().do_GET()
        else:
            self.send_error(404)

    def do_POST(self):
        if self.path != "/oauth/token":
            self.send_error(404)
            return
        size = int(self.headers.get("Content-Length", "0"))
        token = parse_qs(self.rfile.read(size).decode()).get("subject_token")
        if token == ["onboarding-fixture"]:
            self.json({"access_token": "fixture-token"})
        else:
            self.json({"error": "invalid_grant", "message": "The pairing code expired."}, 400)


API = {
    "/api/auth/session": {"authenticated": True},
    "/api/mobile/home": {"host": _HOST, "worktreeCount": 0},
    "/api/mobile/workspaces": {"host": _HOST, "repo": "Fixture repository", "checkouts": []},
    "/api/mobile/agents": {"repo": "Fixture repository", "checkouts": {}, "agents": []},
    "/api/mobile/workspace-statuses": [],
    "/api/mobile/workspace-disclosure": [],
    "/api/mobile/workspace-preferences": {"preferences": {}},
}


def catalog(base, *, populated=False):
    tap = lambda label: {"verb": "tap-on", "strategy": "text", "selector": label}
    paste = lambda value: {"verb": "input-text", "strategy": "id", "selector": "MobilePairCode",
                            "text": value, "submit": "Save"}
    fixture = "coding-agent-onboarding-populated" if populated else "coding-agent-onboarding"
    terminal = "populated-workspaces" if populated else "empty-workspaces"
    workspace = "Sandbox workspace" if populated else "No workspaces."
    return {"fixtures": [{
        "id": fixture,
        "reset": base + "/fixture/reset",
        "startLandmark": "Connect your desktop",
        "settleMs": 300,
        "screenshots": True,
        "landmarks": {"unpaired": "Connect your desktop", "paste": "Paste code instead",
                      "error": "Try Again", "paired": "Fixture desktop", terminal: workspace},
        "terminalLandmarks": [terminal],
        "actions": [
            tap("Pair desktop"), tap("Paste code instead"), tap("Try Again"), tap("Scan QR code"),
            tap("Open Fixture desktop"), tap("Refresh workspaces"),
            paste("bad-invite"), paste(base + "/pair#token=onboarding-fixture"),
        ],
    }]}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--wf", required=True, type=Path)
    parser.add_argument("--export", required=True, type=Path)
    parser.add_argument("--store", required=True, type=Path)
    parser.add_argument("--build", required=True)
    parser.add_argument("--max-actions", type=int, default=24)
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--verify-terminal", action="store_true")
    parser.add_argument("--device")
    parser.add_argument("--populated", action="store_true", help="Seed one safe workspace in the mocked desktop")
    parser.add_argument("--replay-to")
    args = parser.parse_args()
    args.store.mkdir(parents=True, exist_ok=True)
    with ThreadingHTTPServer(("127.0.0.1", args.port), partial(Onboarding, export=args.export.resolve(), populated=args.populated)) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{server.server_port}"
        file = args.store / "pilot-catalog.json"
        config = catalog(base, populated=args.populated)
        fixture = config["fixtures"][0]
        file.write_text(json.dumps(config))
        try:
            command = [str(args.wf.resolve()), "fuzzer", "crawl", "--platform", "browser",
                       "--catalog", str(file), "--fixture", fixture["id"],
                       "--store", str(args.store), "--build", args.build]
            if args.device:
                command += ["--device", args.device]
            if args.replay_to:
                return subprocess.run([*command, "--replay-to", args.replay_to], check=False).returncode
            result = subprocess.run([*command, "--max-actions", str(args.max_actions)],
                                    stdout=subprocess.PIPE, text=True, check=False)
            print(result.stdout.strip(), flush=True)
            if result.returncode or not args.verify_terminal:
                return result.returncode
            receipt = json.loads(result.stdout)
            graph = json.loads(Path(receipt["graph"]).read_text())
            destination = next((state for state, fields in graph["identities"].items()
                                if set(fixture["terminalLandmarks"]) & set(fields["landmarks"])), None)
            if destination is None:
                raise RuntimeError("The crawl did not reach the expected workspace list")
            return subprocess.run([*command, "--replay-to", destination], check=False).returncode
        finally:
            server.shutdown()


if __name__ == "__main__":
    raise SystemExit(main())
