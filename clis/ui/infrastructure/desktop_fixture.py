"""Loopback web fixtures for a paired desktop with and without a workspace."""

from base64 import b64encode
from hashlib import sha1
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

from ..infrastructure.paths import write_document
from ..infrastructure.tracing import ingest_origin, with_run_id


PAIRING_KEY = "rca.mobile.connection.t3.v2"
HOST = {"name": "Fixture Workstation", "os": "darwin"}
CHECKOUT = {"id": "fixture::/mobile", "name": "Mobile checkout", "branch": "review", "main": False,
            "directory": "/fixture/mobile", "workspaceStatus": "in-progress"}
THREAD = {"id": "review-fixture", "projectId": "fixture-project", "title": "Review the changed files"}
PREFERENCES = {
    "groupBy": "repo", "sortBy": "recent", "projectOrderBy": "manual", "cardLayout": "detailed",
    "worktreeCardProperties": ["pr", "ports"], "agentActivityDisplayMode": "compact",
    "filters": {
        "hideSleepingWorkspaces": False, "alwaysShowDefaultBranchWorkspace": True,
        "hideDefaultBranchWorkspace": False, "hideAutomationGeneratedWorkspaces": False,
        "hideCliCreatedWorkspaces": False, "hideDetachedHeadWorkspaces": False,
        "hideWorkspacesFromOtherDevices": False, "filterRepoIds": [], "visibleHostIds": None,
    },
}
STATES = ("empty", "populated")
# What the web build draws mascots and letters with.
CANVASKIT = "https://cdn.jsdelivr.net/npm/canvaskit-wasm@0.41.0/"


def response(state, route, query):
    populated = state == "populated"
    workspaces = [CHECKOUT] if populated else []
    active = THREAD["id"] if populated else None
    catalog = {"host": HOST, "repo": "Fixture repository", "checkouts": workspaces}
    return {
        "/api/mobile/home": {"host": HOST, "worktreeCount": len(workspaces)},
        "/api/mobile/workspaces": {"active": active, "sessions": [THREAD] if populated else []} if "checkout" in query else catalog,
        "/api/mobile/workspace-preferences": {"preferences": PREFERENCES},
        "/api/mobile/workspace-disclosure": [],
        "/api/mobile/workspace-tabs": {"checkout": CHECKOUT["id"], "directory": CHECKOUT["directory"],
                                       "threadId": THREAD["id"], "active": None, "tabs": []},
        "/api/mobile/workspace-statuses": [{"id": "in-progress", "label": "In progress"}],
        "/api/mobile/agents": {"repo": "Fixture repository", "agents": [], "checkouts": {}},
        "/api/mobile/source-control/checkout": CHECKOUT,
        "/api/auth/session": {"authenticated": True},
        "/api/orchestration/threads/review-fixture/bounded": {
            "snapshotSequence": 1, "projection": {"thread": THREAD, "messages": [
                {"id": "fixture-message", "role": "assistant", "text": "Ready to review."},
            ]},
        },
        "/api/projects": {"projects": [{"id": THREAD["projectId"], "workspaceRoot": CHECKOUT["directory"]}]},
    }.get(route)


def page_of(export: Path, relative: str) -> Path | None:
    """The page Expo wrote for an address; a folder or page named `[id]` stands for any one part of it."""
    folders = [export]
    *parents, name = relative.rstrip("/").split("/")
    for part in parents:
        folders = [found for folder in folders for found in (folder / part, *sorted(folder.glob("[[]*]"))) if found.is_dir()]
    pages = [page for folder in folders
             for page in (folder / f"{name}.html", folder / name / "index.html", *sorted(folder.glob("[[]*].html")), *sorted(folder.glob("[[]*]/index.html")))]
    return next((page for page in pages if page.is_file() and page.resolve().is_relative_to(export)), None)


class DesktopHandler(SimpleHTTPRequestHandler):
    def end_headers(self):
        allowed = f" {CANVASKIT}"
        if os.getenv("WF_UI_TELEMETRY") == "betterstack":
            host = ingest_origin(os.getenv("EXPO_PUBLIC_BETTERSTACK_HOST", ""))
            if host:
                allowed += f" {host}"
        self.send_header("Content-Security-Policy", f"connect-src 'self'{allowed}; form-action 'self'; object-src 'none'; frame-src 'self' blob: data:")
        super().end_headers()

    def send_body(self, body, content_type, status=200):
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def json(self, body, status=200):
        self.send_body(json.dumps(body).encode(), "application/json", status)

    def do_GET(self):
        target = urlsplit(self.path)
        query = parse_qs(target.query)
        state = target.path.rsplit("/", 1)[-1]
        if target.path.startswith("/fixture/desktop/") and state in STATES:
            self.send_response(303)
            self.send_header("Clear-Site-Data", '"storage"')
            self.send_header("Location", with_run_id(f"/mla-tamagui/coding-agent?host=1&desktop={state}",
                                                   query.get("wfRun", [None])[0]))
            self.end_headers()
            return
        if target.path == "/fixture-api/populated/ws" and query.get("wsTicket") == ["fixture-rpc"]:
            self.start_fixture_socket()
            return
        parts = target.path.split("/", 3)
        if len(parts) == 4 and parts[1] == "fixture-api" and parts[2] in STATES:
            if self.headers.get("Authorization") != "Bearer fixture-only":
                self.json({"error": "fixture authentication required"}, 401)
                return
            body = response(parts[2], "/" + parts[3], query)
            self.json(body if body is not None else {"error": "fixture route not enabled"}, 200 if body is not None else 404)
            return
        self.serve_export(target.path, query.get("desktop", [None])[0])

    def serve_export(self, path, state):
        relative = path.removeprefix("/mla-tamagui").lstrip("/")
        candidate = (self.server.export / relative).resolve()
        if not candidate.is_relative_to(self.server.export):
            self.send_error(404)
            return
        if candidate.is_file() and candidate.suffix != ".html":
            self.path = "/" + relative
            super().do_GET()
            return
        page = page_of(Path(self.directory), unquote(relative))
        if page is None:
            self.send_error(404)
            return
        body = page.read_text(encoding="utf-8")
        if relative == "coding-agent" and state in STATES:
            login = f"sessionStorage.setItem('{PAIRING_KEY}',JSON.stringify({{endpoint:location.origin+"
            login += json.dumps(f"/fixture-api/{state}") + ",token:'fixture-only'}));"
            body = body.replace("<head>", f"<head><script>{login}</script>", 1)
        self.send_body(body.encode(), "text/html; charset=utf-8")

    def start_fixture_socket(self):
        key = self.headers.get("Sec-WebSocket-Key")
        if not key:
            self.send_error(400)
            return
        digest = sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()
        self.send_response(101)
        self.send_header("Upgrade", "websocket")
        self.send_header("Connection", "Upgrade")
        self.send_header("Sec-WebSocket-Accept", b64encode(digest).decode())
        self.end_headers()
        self.close_connection = True
        try:
            while self.connection.recv(4096):
                pass
        except (TimeoutError, ConnectionError):
            return

    def do_POST(self):
        if self.path == "/fixture-api/populated/api/auth/websocket-ticket/rpc" and self.headers.get("Authorization") == "Bearer fixture-only":
            self.json({"ticket": "fixture-rpc"})
        else:
            self.json({"error": "read-only fixture"}, 405)


def serve(export, output, port):
    export = export.resolve()
    if not (export / "coding-agent/index.html").is_file() and not (export / "coding-agent.html").is_file():
        raise ValueError("Build the app web export with wf test prepare --web")
    output = output.resolve()
    with ThreadingHTTPServer(("127.0.0.1", port), lambda *args: DesktopHandler(*args, directory=export)) as server:
        server.export = export
        base = f"http://127.0.0.1:{server.server_port}"
        fixtures = [{"id": "app-scenarios", "reset": f"{base}/mla-tamagui"}]
        for state in STATES:
            empty = state == "empty"
            ready = "No workspaces." if empty else CHECKOUT["name"]
            done = "No workspaces." if empty else THREAD["title"]
            write_document(output / f"{state}.json", {"conditions": {"visible": {"text": done}}})
            fixtures.append({"id": f"desktop-{state}", "reset": f"{base}/fixture/desktop/{state}",
                             "startLandmark": ready, "screenshots": True, "settleMs": 300,
                             "journeys": {"desktop-workspaces": f"{state}.json"},
                             "actions": [{"verb": "tap-on", "strategy": "text",
                                          "selector": "Refresh workspaces" if empty else CHECKOUT["name"]}],
                             "states": {"auth": "mock paired desktop", "permissions": "camera and microphone unused",
                                        "flags": "web export", "writes": "disabled", "workspaceData": state}})
        catalog = output / "catalog.json"
        write_document(catalog, {"fixtures": fixtures})
        print(json.dumps({"schema": "fuzzer-fixture/1", "ok": True, "base": base, "catalog": str(catalog)}), flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            return 0
