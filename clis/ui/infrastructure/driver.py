"""Drive one fixture through the existing wf harness command surface."""

from collections.abc import Callable
from contextlib import contextmanager, suppress
import json
import subprocess
from uuid import uuid4

from ..domain.interaction import DriverError, HarnessTimeout, literal_selector, fixture_composer


RECORDING_MARKERS = frozenset({
    "wf-browser-tap-indicator", "wf-browser-drag-indicator",
    "wf-browser-drag-indicator-end", "wf-browser-stroke-indicator",
})


IOS_DRIVERS = ("appium", "idb")


class HarnessDriver:
    def __init__(self, wf, platform, device, *, ios_driver=None):
        self.platform = platform
        self.ios_driver = ios_driver
        self.command = [str(wf), platform]
        self.target = ["--device", device]
        self._paired_hierarchies = True
        if ios_driver is not None:
            self.target += ["--driver", ios_driver]

    def _run(self, verb, *arguments, timeout=60):
        try:
            process = subprocess.run(
                [*self.command, verb, *arguments, *self.target],
                capture_output=True, text=True, timeout=timeout, check=False,
            )
        except subprocess.TimeoutExpired as error:
            raise HarnessTimeout(verb, f"harness command exceeded {timeout} seconds") from error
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

    def console_logs_since(self, cursor):
        return self._run("get-logs-since", str(cursor), timeout=5)

    def last_lines(self, count: int) -> list[str]:
        """The end of the page's console; a phone keeps none for the driver."""
        return self.console_logs_since(0)["lines"][-count:] if self.platform == "browser" else []

    def observe_for_path(self):
        if self.platform != "browser":
            return self.observe()
        trees = None
        if self._paired_hierarchies:
            try:
                trees = self._run("hierarchy", "--paired")
            except DriverError as error:
                if str(error) != "hierarchy: unexpected argument '--paired' found":
                    raise
                self._paired_hierarchies = False
        if trees is not None:
            dom, accessibility = trees["dom"], trees["accessibility"]
        else:
            dom = self._run("hierarchy", "--markup")["elements"]
            accessibility = self._run("hierarchy", "--interactive")["elements"]
        marker_paths = tuple(row["locator"] + " > " for row in dom
                             if row.get("id") in RECORDING_MARKERS and row.get("locator"))
        dom = [row for row in dom if row.get("id") not in RECORDING_MARKERS
               and not (row.get("locator") or "").startswith(marker_paths)]
        return {
            "dom": dom,
            "accessibility": accessibility,
            "route": next((row.get("label") for row in dom if row.get("id") == "fuzzer-fixture-route"), None),
        }

    def element(self, strategy, selector):
        return self._run("get-element", f"--{strategy}", selector)

    def assert_visible(self, strategy, selector, *, timeout_ms=None):
        if timeout_ms is not None:
            return self._run("assert-visible", f"--{strategy}", selector, "--timeout", str(timeout_ms),
                             timeout=timeout_ms / 1000 + 15)
        return self._run("assert-visible", f"--{strategy}", selector)

    def tap(self, strategy, selector, *, within=None, css=None):
        if strategy not in ("id", "text"):
            raise DriverError("tap-on", "expected an id or text selector")
        if (within or css) and self.platform != "browser":
            raise DriverError("tap-on", "a containing element is only supported by the browser")
        if within:
            css = f'[data-testid="{within}"] *'
        scope = ("--css", css) if css else ()
        return self._run("tap-on", f"--{strategy}", selector, *scope)

    def compose_fixture(self, anchor, text):
        frame = fixture_composer(self.observe_for_path(), anchor) if self.ios_driver == "appium" else None
        if not frame:
            raise DriverError("input-text", "The fixture anchor and unique empty composer must still be visible")
        x, y = round(frame["x"] + frame["width"] / 2), round(frame["y"] + frame["height"] / 2)
        self._run("tap-on", "--point", f"{x},{y}")
        self._run("input-text", text)
        return "fixture-composer"

    def dismiss_sheet(self, observation):
        grabs = [row["frame"] for row in observation
                 if row.get("AXLabel") == "Sheet Grabber" and row.get("visible") and row.get("enabled")]
        surfaces = [row["frame"] for row in observation
                    if row.get("type") == "XCUIElementTypeApplication" and row.get("visible")]
        if self.ios_driver != "appium" or len(grabs) != 1 or len(surfaces) != 1:
            raise DriverError("swipe", "Expected one visible iOS sheet grabber and application")
        grab, app = grabs[0], surfaces[0]
        x, y = round(grab["x"] + grab["width"] / 2), round(grab["y"] + grab["height"] / 2)
        if any(row.get("visible") and (row.get("AXLabel") or "").startswith("Queued message actions for: ")
               for row in observation):
            self._run("tap-on", "--point", f"{x},{round((app['y'] + grab['y']) / 2)}")
            return "sheet-backdrop"
        end = min(y + 250, round(app["y"] + app["height"]) - 16)
        if end - y < 70:
            raise DriverError("swipe", "The sheet has no room for a dismiss gesture")
        self._run("swipe", f"{x},{y}", f"{x},{end}", "--duration", "100")
        return "sheet-grabber"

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

    def gesture(self, action, observation):
        verb = action["verb"]
        if verb == "back":
            if self.platform == "android":
                self._run("back")
            else:
                self.tap("text", literal_selector("Back"))
        elif verb == "dismiss":
            if self.platform == "ios":
                self.dismiss_sheet(observation)
            elif self.platform == "browser":
                self._run("press-key", "Escape")
            else:
                self._run("back")
        elif verb == "swipe" and self.platform == "browser":
            if "within" in action:
                scope, handle = action["within"], action["selector"]
                target = self.element("css", f'[data-testid="{scope}"] [data-testid="{handle}"]')
            else:
                target = self.element(action["strategy"], literal_selector(action["selector"]))
            if not target or not target.get("bounds"):
                raise DriverError("swipe", "The gesture target is no longer visible")
            bounds = target["bounds"]
            start = f"{round(bounds['cx'])},{round(bounds['cy'])}"
            if "toId" in action:
                destination = self.element("id", literal_selector(action["toId"]))
                if not destination or not destination.get("bounds"):
                    raise DriverError("swipe", "The gesture destination is no longer visible")
                end = f"{round(destination['bounds']['cx'])},{round(destination['bounds']['cy'])}"
            else:
                x, y = action["to"]
                end = f"{x}%,{y}%"
            self._run("swipe", start, end, "--duration", str(action.get("duration", 400)))
        elif verb == "draw-strokes-on" and self.platform in ("browser", "android"):
            self._run(verb, f"--{action['strategy']}", literal_selector(action["selector"]),
                      "--source", action["source"], "--human=false")
        elif verb == "scroll":
            point = lambda pair: f"{pair[0]},{pair[1]}"
            self._run("swipe", point(action["from"]), point(action["to"]), "--duration", "300")
        else:
            raise DriverError("gesture", f"Unsupported gesture {verb!r}")

    def scroll_to(self, strategy: str, selector: str, *, up: bool = False) -> None:
        """Swipes to an element further down, or further up; a page without it stays where it ends."""
        with suppress(DriverError):
            self._run("scroll-until-visible", f"--element-{strategy}", literal_selector(selector),
                      "--direction", "UP" if up else "DOWN", "--timeout", "6000")

    def screenshot(self, path):
        return self._run("take-screenshot", str(path))

    def layers(self, path: str) -> object:
        return self._run("layers", "--screen", "--out", str(path))

    @property
    def records(self) -> dict[str, tuple[str, Callable[[str], object]]]:
        """What a screen is kept as, each by its name and how it is written; only a page can say how it was drawn."""
        drawn = {"layers": ("layers.json", self.layers)} if self.platform == "browser" else {}
        return {"screenshot": ("png", self.screenshot), **drawn}

    def enter_text(self, text):
        return self._run("input-text", text)

    def open(self, url: str, *, relaunch: bool = False) -> None:
        self._run("open-link", url, *(["--relaunch"] if relaunch else []))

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
        driver._run("start-device", "--headless", "--plain", "--no-markers")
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
