"""Visit exactly the screens of a screen list, and say of each whether it was reached."""

from collections import Counter
from collections.abc import Callable
from functools import partial
from time import monotonic
from typing import Any, Protocol

from ..domain.arrival import Arrival, arrival, picture
from ..domain.interaction import DriverError
from .crawl import matching, perform, visible_rows
from .ports import Document

ARRIVE_MS = 10_000


class Captures(Protocol):
    def save(self, screen: str, observation: object, screenshot: Callable[[str], object], /) -> Document: ...


class NotReached(Exception):
    pass


def _address(reset: str, opening: Document) -> str:
    joined = "&" if "?" in opening["at"] else "?"
    return f"{reset}{opening['at']}{joined}scenario={opening['scenario']}"


def _offers(action: Document, tap: dict[str, str], observation: Any) -> Arrival:
    if matching(visible_rows(observation, selectors=True), action):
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
        self.driver.open(_address(self.reset, opening))
        before = None
        for tap in opening["tap"]:
            action = {"verb": "tap-on", "strategy": tap["strategy"], "selector": tap["value"]}
            shown = self._settled(partial(_offers, action, tap))
            before = picture(shown)
            perform(self.driver, action, shown)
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
