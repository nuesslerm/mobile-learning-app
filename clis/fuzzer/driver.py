"""Drive one fixture through the existing wf harness command surface."""

from contextlib import contextmanager
import json
import subprocess
from uuid import uuid4


class DriverError(RuntimeError):
    def __init__(self, verb, message, evidence=None):
        super().__init__(f"{verb}: {message}")
        self.verb = verb
        self.evidence = evidence



def visible_labels(observation):
    if isinstance(observation, list):
        return {row.get("AXLabel") or row.get("AXValue") for row in observation
                if row.get("visible") and row.get("enabled")}
    if "dom" in observation:
        labels = visible_labels({"elements": observation["dom"]})
        labels.update(row.get("name") for row in observation["accessibility"])
        return labels
    return {row.get(field) for row in observation.get("elements", []) for field in ("label", "text")}


def literal_selector(label):
    special = frozenset(r"\.^$*+?{}[]|()")
    return "^" + "".join(("\\" if char in special else "") + char for char in label) + "$"


class HarnessDriver:
    def __init__(self, wf, platform, device, *, ios_driver=None):
        self.platform = platform
        self.ios_driver = ios_driver
        self.command = [str(wf), platform]
        self.target = ["--device", device]
        if ios_driver is not None:
            self.target += ["--driver", ios_driver]

    def _run(self, verb, *arguments):
        try:
            process = subprocess.run(
                [*self.command, verb, *arguments, *self.target],
                capture_output=True, text=True, timeout=60, check=False,
            )
        except subprocess.TimeoutExpired as error:
            raise DriverError(verb, "harness command exceeded 60 seconds") from error
        except UnicodeError as error:
            raise DriverError(verb, "harness response is not UTF-8") from error
        except OSError as error:
            raise DriverError(verb, error.strerror or "could not start harness") from error
        try:
            reply = json.loads(process.stdout)
        except ValueError as error:
            raise DriverError(verb, f"invalid harness response (exit {process.returncode})") from error
        if not isinstance(reply, dict):
            raise DriverError(verb, "harness response must be an object")
        if process.returncode or reply.get("ok") is not True:
            raise DriverError(verb, reply.get("error", "harness command failed"), reply.get("evidence"))
        return reply.get("result")

    def observe(self):
        return self._run("hierarchy")

    def observe_for_path(self):
        if self.platform == "browser":
            return {
                "dom": self._run("hierarchy", "--markup")["elements"],
                "accessibility": self._run("hierarchy", "--interactive")["elements"],
            }
        return self.observe()

    def element(self, strategy, selector):
        return self._run("get-element", f"--{strategy}", selector)

    def assert_visible(self, strategy, selector):
        return self._run("assert-visible", f"--{strategy}", selector)

    def tap(self, strategy, selector):
        if strategy not in ("id", "text"):
            raise DriverError("tap-on", "expected an id or text selector")
        return self._run("tap-on", f"--{strategy}", selector)

    def tap_observed(self, label, selector, observation):
        if self.ios_driver == "appium" and isinstance(observation, list):
            names = [row.get("AXUniqueId") for row in observation
                     if row.get("type") == "XCUIElementTypeButton" and row.get("AXLabel") == label
                     and row.get("visible") and row.get("enabled")]
            if len(names) == 1 and names[0]:
                result = self._run("tap-button", "--name", names[0], "--label", label)
                if result["tapped"]:
                    return "native-button"
        self.tap("text", selector)
        return "selector"

    def open(self, url):
        self._run("open-link", url)

    @classmethod
    @contextmanager
    def connect(cls, wf, platform, *, device=None, ios_driver=None):
        if platform not in ("browser", "ios", "android"):
            raise DriverError("connect", "expected browser, ios or android")
        if ios_driver is not None and platform != "ios":
            raise DriverError("connect", "the iOS driver can only be set on iOS")
        if device is not None:
            yield cls(wf, platform, device, ios_driver=ios_driver)
            return
        if platform != "browser":
            raise DriverError("connect", "a provisioned device is required")
        driver = cls(wf, platform, f"fuzzer-{uuid4().hex}")
        driver._run("start-device", "--headless", "--plain")
        try:
            yield driver
        except BaseException as error:
            try:
                driver._run("stop-device")
            except DriverError as cleanup:
                raise error from cleanup
            raise
        else:
            driver._run("stop-device")
