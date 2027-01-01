"""An iOS export, served on loopback as the update Expo Go opens."""

from base64 import b64encode
from datetime import datetime, timezone
from functools import partial
from hashlib import sha1
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import mimetypes
from pathlib import Path
from uuid import uuid4

from ..application.ports import Document
from .app_export import APP_CONFIG
from .paths import read_document, write_document

# A visit loads the whole bundle again.
ARRIVE_MS = 20_000
# RFC 6455, 1.3
WEBSOCKET = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"


def _files(export: Path) -> Document | None:
    metadata = export / "metadata.json"
    return read_document(metadata)["fileMetadata"].get("ios") if metadata.is_file() else None


def is_update(export: Path) -> bool:
    return _files(export) is not None


def _asset(base: str, asset: dict[str, str]) -> Document:
    kind = mimetypes.guess_type(f"asset.{asset['ext']}")[0] or "application/octet-stream"
    # The device keeps an asset as its key and its extension, and looks a page of the app up by that name.
    return {"key": Path(asset["path"]).stem, "url": f"{base}/{asset['path']}", "fileExtension": f".{asset['ext']}", "contentType": kind}


def manifest(export: Path, base: str) -> Document:
    files, config = _files(export), read_document(export / APP_CONFIG)
    assert files is not None
    host = base.removeprefix("http://")
    return {
        # Expo Go keeps updates by scope and time, and a bundle by its key: a rebuilt export has to differ in each.
        "id": str(uuid4()),
        "createdAt": datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z"),
        "runtimeVersion": f"exposdk:{config['sdkVersion']}",
        "launchAsset": {"key": Path(files["bundle"]).stem, "contentType": "application/javascript", "url": f"{base}/{files['bundle']}"},
        "assets": [_asset(base, asset) for asset in files["assets"]],
        "metadata": {},
        "extra": {"expoClient": {**config, "hostUri": host}, "expoGo": {}, "scopeKey": f"@anonymous/{config['slug']}-{host}"},
    }


class UpdateServer(ThreadingHTTPServer):
    def __init__(self, export: Path, port: int) -> None:
        super().__init__(("127.0.0.1", port), partial(UpdateHandler, directory=str(export)))
        self.base = f"http://127.0.0.1:{self.server_port}"
        self.document = json.dumps(manifest(export, self.base)).encode()


class UpdateHandler(SimpleHTTPRequestHandler):
    """Every address that is no file of the export is the app itself, so each `visit-…` opens it anew."""

    def _hold(self, key: str) -> None:
        """Expo Go asks for a developer server's message socket, and polls ever faster, for as long as it is open, when refused."""
        self.send_response(101)
        for name, value in {"Upgrade": "websocket", "Connection": "Upgrade",
                            "Sec-WebSocket-Accept": b64encode(sha1((key + WEBSOCKET).encode()).digest()).decode()}.items():
            self.send_header(name, value)
        self.end_headers()
        self.close_connection = True
        while self.rfile.read1():
            pass

    def do_GET(self) -> None:
        if key := self.headers.get("Sec-WebSocket-Key"):
            self._hold(key)
            return
        if Path(self.translate_path(self.path)).is_file():
            super().do_GET()
            return
        assert isinstance(self.server, UpdateServer)
        self.send_response(200)
        for name, value in {"expo-protocol-version": "0", "expo-sfv-version": "0", "cache-control": "private, max-age=0",
                            "content-type": "application/expo+json", "content-length": str(len(self.server.document))}.items():
            self.send_header(name, value)
        self.end_headers()
        self.wfile.write(self.server.document)


def serve(export: Path, output: Path, port: int) -> int:
    export = export.resolve()
    if not (export / APP_CONFIG).is_file():
        raise ValueError("Build the iOS export with `wf ui crawl fixture build --platform ios`")
    with UpdateServer(export, port) as server:
        catalog = output.resolve() / "catalog.json"
        write_document(catalog, {"fixtures": [{"id": "app-scenarios", "reset": f"exp://127.0.0.1:{server.server_port}/visit-{{visit}}/--",
                                               "arriveMs": ARRIVE_MS}]})
        print(json.dumps({"schema": "fuzzer-fixture/1", "ok": True, "base": server.base, "catalog": str(catalog)}), flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
    return 0
