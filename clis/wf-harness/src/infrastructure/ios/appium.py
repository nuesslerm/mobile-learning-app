"""Serve the harness's iOS device protocol over a loopback Appium session."""
import base64
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET


TYPING_KEYS_PER_SECOND = 5


class AppiumError(RuntimeError):
    def __init__(self, value):
        self.code = value.get("error")
        super().__init__(value.get("message") or self.code or "Appium command failed")


class Appium:
    def __init__(self, udid):
        url = os.getenv("WF_IOS_APPIUM_URL", "http://127.0.0.1:4723")
        endpoint = urllib.parse.urlsplit(url)
        if (endpoint.scheme != "http" or endpoint.hostname not in ("127.0.0.1", "::1")
                or endpoint.username or endpoint.query or endpoint.fragment):
            raise ValueError("WF_IOS_APPIUM_URL must be a loopback HTTP endpoint")
        self.url = url.rstrip("/")
        self.udid = udid
        self.bundle = os.getenv("WF_IOS_APP_ID") or "host.exp.Exponent"
        key = hashlib.sha256(f"{self.url}/{udid.upper()}".encode()).hexdigest()[:20]
        folder = Path(os.getenv("RUNNER_TEMP") or tempfile.gettempdir())
        self.record = folder / f"wf-appium-{key}.json"
        self.session = None
        self.screen_scale = None

    def request(self, method, path, value=None, timeout=45):
        data = None if value is None else json.dumps(value).encode()
        request = urllib.request.Request(self.url + path, data, method=method,
                                         headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                return json.load(response)["value"]
        except urllib.error.HTTPError as error:
            body = error.read()
            try:
                details = json.loads(body)["value"]
            except (ValueError, KeyError):
                raise RuntimeError(f"Appium {method} {path} returned HTTP {error.code}") from error
            raise AppiumError(details) from error
        except TimeoutError as error:
            operation = "session creation" if path == "/session" else "driver command"
            raise RuntimeError(f"Appium {method} {operation} timed out after {timeout}s") from error
        except urllib.error.URLError as error:
            raise RuntimeError(f"Cannot reach Appium at {self.url}: {error.reason}") from error

    def driver(self, method, path, value=None, timeout=45):
        return self.request(method, f"/session/{self.session}{path}", value, timeout=timeout)

    def mobile(self, method, *, timeout=45, **args):
        return self.driver("POST", "/execute/sync", {"script": f"mobile: {method}", "args": [args]}, timeout=timeout)

    def save_record(self, value):
        pending = self.record.with_suffix(".tmp")
        pending.write_text(json.dumps(value))
        pending.replace(self.record)

    def connect(self, previous):
        if previous and previous.get("bundle") == self.bundle:
            self.session = previous["session"]
            return
        if previous:
            try:
                self.request("DELETE", "/session/" + previous["session"])
            except AppiumError as error:
                if error.code != "invalid session id":
                    raise
        caps = {"platformName": "iOS", "appium:automationName": "XCUITest",
                "appium:udid": self.udid, "appium:bundleId": self.bundle, "appium:noReset": True,
                "appium:forceAppLaunch": False, "appium:shouldTerminateApp": False,
                "appium:newCommandTimeout": 600, "appium:waitForIdleTimeout": 2,
                "appium:connectHardwareKeyboard": False, "appium:settings[snapshotMaxDepth]": 80,
                "appium:maxTypingFrequency": TYPING_KEYS_PER_SECOND,
                "appium:wdaLaunchTimeout": 150_000, "appium:wdaStartupRetries": 1}
        session = self.request("POST", "/session", {"capabilities": {"alwaysMatch": caps}}, timeout=180)
        self.session = session["sessionId"]
        self.save_record({"bundle": self.bundle, "session": self.session})

    def perform(self, command):
        with self.record.with_suffix(".lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            if command[0] == "stop-session":
                if self.record.exists():
                    try:
                        self.session = json.loads(self.record.read_text())["session"]
                        self.driver("DELETE", "")
                    except AppiumError as error:
                        if error.code != "invalid session id":
                            raise
                    self.record.unlink(missing_ok=True)
                return
            saved = json.loads(self.record.read_text()) if self.record.exists() else None
            if command[0] == "stop-recording" and (not saved or saved.get("bundle") != self.bundle or not saved.get("recording")):
                raise RuntimeError("no recording for this Appium device and app")
            self.connect(saved)
            try:
                return self.dispatch(command)
            except AppiumError as error:
                # A simulator reboot kills WebDriverAgent while Appium keeps the session: its commands cannot be proxied.
                gone = error.code == "invalid session id" or "Could not proxy command to the remote server" in str(error)
                if not gone or command[0] == "stop-recording":
                    raise
                self.record.unlink(missing_ok=True)
                self.connect(None)
                return self.dispatch(command)

    def start_recording(self, path):
        destination = Path(path).absolute()
        if not destination.parent.is_dir():
            raise ValueError(f"Recording directory does not exist: {destination.parent}")
        if self.mobile("getXCTestScreenRecordingInfo") is not None:
            raise RuntimeError("this Appium session is already recording")
        recording = self.mobile("startXCTestScreenRecording")
        if not isinstance(recording, dict) or not recording.get("uuid"):
            raise RuntimeError("Appium did not return a screen recording identifier")
        saved = json.loads(self.record.read_text())
        saved["recording"] = {"uuid": recording["uuid"], "path": str(destination)}
        try:
            self.save_record(saved)
        except OSError:
            self.mobile("stopXCTestScreenRecording", timeout=120)
            raise

    def stop_recording(self):
        saved = json.loads(self.record.read_text())
        recording = saved["recording"]
        active = self.mobile("getXCTestScreenRecordingInfo")
        if not isinstance(active, dict) or active.get("uuid") != recording["uuid"]:
            raise RuntimeError("the saved Appium recording is no longer active")
        destination = Path(recording["path"])
        pending = tempfile.NamedTemporaryFile(dir=destination.parent, delete=False)
        temporary = Path(pending.name)
        try:
            with pending:
                finished = self.mobile("stopXCTestScreenRecording", timeout=120)
                if isinstance(finished, dict):
                    if finished.get("uuid") != recording["uuid"]:
                        raise RuntimeError("Appium returned a different screen recording")
                    encoded = finished.get("payload")
                else:
                    encoded = finished
                if not isinstance(encoded, str) or not encoded:
                    raise RuntimeError("Appium returned an empty screen recording")
                pending.write(base64.b64decode(encoded, validate=True))
            temporary.replace(destination)
        finally:
            temporary.unlink(missing_ok=True)
        del saved["recording"]
        self.save_record(saved)
        return str(destination)

    def tree(self):
        # The first snapshot after the app relaunches waits for XCTest to attach to the new process: 24-60 s in Expo Go.
        root = ET.fromstring(self.driver("GET", "/source", timeout=150))
        rows = []
        for row in root.iter():
            if not row.tag.startswith("XCUIElementType"):
                continue
            frame = {key: float(row.get(key, "0")) for key in ("x", "y", "width", "height")}
            # XCUITest's visible flag is false for every labelled React Native view in Expo Go on Xcode 27, so a view with
            # a size counts as shown, as idb's rows do; the caller clips it to the screen.
            rows.append({"AXUniqueId": row.get("name") or "", "AXLabel": row.get("label") or "",
                         "AXValue": row.get("value") or "", "type": row.tag,
                         "visible": frame["width"] > 0 and frame["height"] > 0,
                         "enabled": row.get("enabled") == "true", "frame": frame})
        return rows

    def gesture(self, points, durations, hold=0):
        def move(point, ms):
            return {"type": "pointerMove", "origin": "viewport",
                    "x": round(point[0]), "y": round(point[1]), "duration": ms}

        actions = [move(points[0], 0), {"type": "pointerDown", "button": 0}]
        if hold:
            actions.append({"type": "pause", "duration": hold})
        actions.extend(move(point, duration) for point, duration in zip(points[1:], durations))
        actions.append({"type": "pointerUp", "button": 0})
        self.driver("POST", "/actions", {"actions": [
            {"type": "pointer", "id": "finger", "parameters": {"pointerType": "touch"}, "actions": actions}
        ]})

    def keys(self, text):
        # Controlled native inputs can lose keys at the default XCTest typing rate.
        timeout = 45 + math.ceil(len(text) / TYPING_KEYS_PER_SECOND)
        self.driver("POST", "/keys", {"value": list(text)}, timeout=timeout)

    def dispatch(self, command):
        op, *args = command
        if op == "start-recording":
            return self.start_recording(args[0])
        if op == "stop-recording":
            return self.stop_recording()
        if op == "tree":
            return self.tree()
        if op == "keyboard":
            return self.mobile("isKeyboardShown")
        if op == "screen":
            rect = self.driver("GET", "/window/rect")
            if self.screen_scale is None:
                self.screen_scale = self.mobile("deviceScreenInfo")["scale"]
            return {"width": rect["width"], "height": rect["height"], "dpr": self.screen_scale}
        if op == "stop":
            return self.mobile("terminateApp", bundleId=self.bundle)
        if op == "open":
            return self.mobile("deepLink", url=args[0])
        if op == "tap-labeled-button":
            name, label = map(json.dumps, args)
            matches = self.driver("POST", "/elements", {
                "using": "-ios predicate string",
                "value": f"type == 'XCUIElementTypeButton' AND name == {name} AND label == {label} AND visible == 1 AND enabled == 1",
            })
            if len(matches) == 1:
                element = matches[0]["element-6066-11e4-a52e-4f735466cecf"]
                self.driver("POST", f"/element/{element}/click", {})
                return True
            return False
        if op == "tap":
            return self.gesture([args], [], hold=35)
        if op == "swipe":
            start, end, ms = args
            return self.gesture([start], [], hold=ms) if start == end else self.gesture([start, end], [ms])
        if op == "stroke":
            source = args[0]
            points = [source[0]]
            for (x, y), (end_x, end_y) in zip(source, source[1:]):
                steps = max(1, math.ceil(math.hypot(end_x - x, end_y - y) / 4))
                points.extend((x + (end_x - x) * i / steps, y + (end_y - y) * i / steps)
                              for i in range(1, steps + 1))
            return self.gesture(points, [18] * (len(points) - 1), hold=18)
        if op == "text":
            return self.keys(args[0])
        if op == "key":
            return self.mobile("performIoHidEvent", page=7, usage=args[0], durationSeconds=0.005)
        if op in ("select-all", "end"):
            key = "a" if op == "select-all" else "XCUIKeyboardKeyDownArrow"
            return self.mobile("keys", keys=[{"key": key, "modifierFlags": 1 << 4}])
        if op == "screenshot":
            Path(args[0]).write_bytes(base64.b64decode(self.driver("GET", "/screenshot")))
            return
        raise ValueError(f"Unknown Appium iOS command {op}")


def main():
    driver = None
    for line in sys.stdin:
        try:
            if driver is None:
                driver = Appium(sys.argv[1])
            result = driver.perform(json.loads(line))
            print(json.dumps({"value": result}), flush=True)
        except (ValueError, KeyError, OSError, RuntimeError, ET.ParseError) as error:
            print(json.dumps({"error": str(error)}), flush=True)


if __name__ == "__main__":
    main()
