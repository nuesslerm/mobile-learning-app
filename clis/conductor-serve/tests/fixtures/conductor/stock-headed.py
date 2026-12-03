"""Measure whether the pinned stock app exposes its sign-in page to our harness on a fresh hosted Mac."""
import json
import os
import plistlib
from pathlib import Path
import re
import signal
import subprocess
import sys
import time
from urllib.error import URLError
from urllib.request import urlopen


def renderer_ready(endpoint):
    try:
        with urlopen(f"{endpoint}/json/list", timeout=1) as response:
            pages = [item["url"] for item in json.load(response)
                     if item["type"] == "page" and not item["url"].startswith("devtools://")]
        return len(pages) == 1 and pages[0].startswith("tauri://localhost/")
    except (TimeoutError, URLError, ConnectionError):
        return False


def database_locations(profile, app_data):
    locations = {}
    for location, directory in (("requestedProfile", profile), ("macApplicationSupport", app_data)):
        try:
            with (directory / "conductor.db").open("rb") as database:
                locations[location] = database.read(16) == b"SQLite format 3\x00"
        except FileNotFoundError:
            locations[location] = False
    return locations


def main(root):
    output = root / "headed"
    output.mkdir()
    status = {"flow": "desktop-startup", "driver": "lua", "headed": True, "ok": False}
    app = root / "vendor/Conductor.app/Contents/MacOS/Conductor"
    profile = root / "stock-profile"
    with (app.parents[1] / "Info.plist").open("rb") as info:
        bundle_id = plistlib.load(info)["CFBundleIdentifier"]
    app_data = Path.home() / "Library/Application Support" / bundle_id
    status["databaseLocations"] = {"beforeLaunch": database_locations(profile, app_data)}
    diagnostics = Path.home() / "Library/Logs/DiagnosticReports"
    existing_crashes = set(diagnostics.glob("conductor-native-server*.ips"))
    launch_log = root / "stock-stderr.log"
    with launch_log.open("wb") as stderr:
        process = subprocess.Popen([app, f"--user-data-dir={profile}", "--remote-debugging-address=127.0.0.1",
                                "--remote-debugging-port=0"], start_new_session=True,
                               stdout=subprocess.DEVNULL, stderr=stderr)
    try:
        status["stage"] = "attach"
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise RuntimeError(f"Stock app exited with {process.returncode}")
            listener = re.search(rb"DevTools listening on ws://127\.0\.0\.1:(\d+)/", launch_log.read_bytes())
            if listener:
                endpoint = f"http://127.0.0.1:{int(listener[1])}"
                if renderer_ready(endpoint):
                    break
            time.sleep(0.25)
        else:
            raise TimeoutError("Stock Conductor renderer unavailable after 60 seconds")
        status["stage"] = "observe-sign-in"
        subprocess.run(["wf", "browser", "test", Path(__file__).with_name("desktop-startup.lua"),
                        "--cdp-endpoint", endpoint, "--test-output-dir", output], timeout=70, check=True)
        status["databaseLocations"]["afterSignInObservation"] = database_locations(profile, app_data)
        status["ok"] = json.loads((output / "report.json").read_text())["ok"] and (output / "run.mp4").stat().st_size > 0
        if not status["ok"]:
            raise RuntimeError("Missing sign-in evidence")
    finally:
        status["nativeCrashReports"] = len(set(diagnostics.glob("conductor-native-server*.ips")) - existing_crashes)
        status["ok"] = status["ok"] and not status["nativeCrashReports"]
        (output / "status.json").write_text(json.dumps(status) + "\n")
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
    if not status["ok"]:
        raise RuntimeError("Stock native server crashed during observation")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
