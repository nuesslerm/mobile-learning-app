"""Visit exactly the screens of a screen list, and say of each whether it was reached."""

from collections import Counter
from collections.abc import Callable
from functools import partial
from time import monotonic
from typing import Any, Protocol
from uuid import uuid4

from ..domain.arrival import Arrival, arrival, picture
from ..domain.identity import on_screen
from ..domain.interaction import DriverError
from .crawl import matching, perform, visible_rows
from .ports import Document

ARRIVE_MS = 10_000
# Expo Go frees little of what an opened app held: about 150 visits in one process filled 74 GB.
VISITS_PER_LAUNCH = 15


class Captures(Protocol):
    def save(self, screen: str, observation: object, screenshot: Callable[[str], object], /) -> Document: ...


class NotReached(Exception):
    pass


def _address(reset: str, opening: Document) -> str:
    """A reset with `{visit}` in it is new to the device each time, so a native app starts afresh as a page does."""
    reset = reset.replace("{visit}", uuid4().hex[:8])
    joined = "&" if "?" in opening["at"] else "?"
    return f"{reset}{opening['at']}{joined}scenario={opening['scenario']}"


def _control(tap: dict[str, str], observation: Any) -> Document | None:
    """The tap on what the screen shows; iOS joins the texts of a row into one label, the row's own text first."""
    shown = on_screen(visible_rows(observation, selectors=True))
    labels = {row.get("label") or row.get("AXLabel") or "" for row in shown} if tap["strategy"] == "text" else set()
    joined = sorted(label for label in labels if label.startswith(tap["value"] + ", "))
    for selector in (tap["value"], *joined):
        action = {"verb": "tap-on", "strategy": tap["strategy"], "selector": selector}
        if matching(shown, action):
            return action
    return None


def _offers(tap: dict[str, str], observation: Any) -> Arrival:
    if _control(tap, observation):
        return Arrival(None)
    return Arrival(f"{tap['value']}, which leads here, is not on the screen", absent=tap)


class Visit:
    def __init__(self, driver: Any, reset: str, captures: Captures, arrive_ms: int) -> None:
        self.driver = driver
        self.reset = reset.rstrip("/")
        self.captures = captures
        self.seconds = arrive_ms / 1000
        self.pictures: dict[str, str] = {}
        self.seen: Any = None
        self.native = "{visit}" in reset
        self.opened = 0

    def _open(self, opening: Document) -> None:
        relaunch = self.native and self.opened % VISITS_PER_LAUNCH == 0
        self.opened += 1
        self.driver.open(_address(self.reset, opening), relaunch=relaunch)
        if relaunch:
            # The first reading waits for the test helper to find the new process, which is no time the screen took.
            self.driver.observe_for_path()

    def _settled(self, check: Callable[[Any], Arrival]) -> Any:
        """What the screen shows once it passes the check and two readings in a row agree, scrolled to what was further down."""
        deadline = monotonic() + self.seconds
        last, scrolled = None, False
        while True:
            self.seen = self.driver.observe_for_path()
            (reason, _, absent), now = check(self.seen), picture(self.seen)
            if reason is None and (now == last or monotonic() >= deadline):
                return self.seen
            if monotonic() >= deadline:
                raise NotReached(reason)
            if absent and now == last and not scrolled:
                self.driver.scroll_to(absent["strategy"], absent["value"])
                scrolled = True
                deadline = monotonic() + self.seconds
            last = now

    def _reach(self, screen: Document) -> Document:
        opening = screen["opening"]
        if opening is None:
            raise NotReached(f"No fixture: {screen['noFixture']}")
        self._open(opening)
        before = None
        for tap in opening["tap"]:
            shown = self._settled(partial(_offers, tap))
            before = picture(shown)
            perform(self.driver, _control(tap, shown), shown)
        shown = self._settled(partial(arrival, screen, before))
        told = arrival(screen, before, shown).told
        first = self.pictures.setdefault(picture(shown), screen["id"])
        if first == screen["id"]:
            return {"toldBy": told}
        if opening["scenario"] != "ready" and not {"landmark", "change"} & set(told):
            raise NotReached(f"Under {opening['scenario']} the screen looks exactly like {first}")
        return {"toldBy": told, "sameAs": first}

    def one(self, screen: Document) -> Document:
        started = monotonic()
        row: Document = {**{key: screen[key] for key in ("id", "name", "route")}, "reached": False}
        self.seen = None
        try:
            row.update(self._reach(screen), reached=True)
        except (NotReached, DriverError) as error:
            row["reason"] = str(error)
        try:
            if self.seen is not None:
                row.update(self.captures.save(screen["id"], self.seen, self.driver.screenshot))
        except DriverError as error:
            row.update(reached=False, reason=row.get("reason", str(error)))
        row["durationMs"] = round((monotonic() - started) * 1000)
        return row


def visit(driver: Any, screens: list[Document], *, reset: str, captures: Captures, arrive_ms: int = ARRIVE_MS) -> Document:
    """One row for each listed screen, in the list's order."""
    visiting = Visit(driver, reset, captures, arrive_ms)
    rows = [visiting.one(screen) for screen in screens]
    counts = Counter("noFixture" if screen["opening"] is None else "reached" if row["reached"] else "notReached"
                     for screen, row in zip(screens, rows, strict=True))
    return {"counts": {"listed": len(rows), **{key: counts[key] for key in ("reached", "notReached", "noFixture")}}, "screens": rows}
