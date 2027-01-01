"""Visit exactly the screens of a screen list, and say of each whether it was reached."""

from collections import Counter
from collections.abc import Callable
from functools import partial
from time import monotonic
from typing import Any, Protocol

from ..domain.arrival import missing, picture
from ..domain.interaction import DriverError
from .crawl import matching, perform, visible_rows
from .ports import Document

ARRIVE_MS = 10_000


class Captures(Protocol):
    def save(self, screen: str, observation: object, screenshot: Callable[[str], object], /) -> Document: ...


class NotReached(Exception):
    pass


def _actions(screen: Document) -> list[Document]:
    if screen["path"] is None:
        raise NotReached("No action leads here, and no scenario provides it")
    for step in screen["path"]:
        if step["event"] not in (None, "onPress"):
            raise NotReached(f"{step['selector']['value']} needs {step['event']}, which a tap does not do")
    return [{"verb": "tap-on", "strategy": step["selector"]["strategy"], "selector": step["selector"]["value"]}
            for step in screen["path"]]


def _path(screen: Document, paths: dict[str, str]) -> str:
    path = paths.get(screen["route"], screen["route"])
    if "[" in path:
        raise NotReached(f"The fixture's paths have no entry for {screen['route']}")
    return path


def _offers(action: Document, observation: Any) -> str | None:
    shown = matching(visible_rows(observation, selectors=True), action)
    return None if shown else f"{action['selector']}, which leads here, is not on the screen"


class Visit:
    def __init__(self, driver: Any, reset: str, paths: dict[str, str], captures: Captures, arrive_ms: int) -> None:
        self.driver = driver
        self.reset = reset.rstrip("/")
        self.paths = paths
        self.captures = captures
        self.seconds = arrive_ms / 1000
        self.pictures: dict[str, str] = {}
        self.seen: Any = None

    def _settled(self, check: Callable[[Any], str | None]) -> Any:
        """What the screen shows once it passes the check and two readings in a row agree."""
        deadline = monotonic() + self.seconds
        last = None
        while True:
            self.seen = self.driver.observe_for_path()
            reason, now = check(self.seen), picture(self.seen)
            if reason is None and (now == last or monotonic() >= deadline):
                return self.seen
            if monotonic() >= deadline:
                raise NotReached(reason)
            last = now

    def _reach(self, screen: Document) -> Document:
        actions, path = _actions(screen), _path(screen, self.paths)
        self.driver.open(self.reset + path)
        before = None
        for action in actions:
            shown = self._settled(partial(_offers, action))
            before = picture(shown)
            perform(self.driver, action, shown)
        shown = self._settled(lambda seen: missing(screen, path, before, seen)[0])
        first = self.pictures.setdefault(picture(shown), screen["id"])
        return {"toldBy": missing(screen, path, before, shown)[1], **({} if first == screen["id"] else {"sameAs": first})}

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


def visit(driver: Any, screens: list[Document], *, reset: str, paths: dict[str, str], captures: Captures,
          arrive_ms: int = ARRIVE_MS) -> Document:
    """One row for each listed screen, in the list's order."""
    visiting = Visit(driver, reset, paths, captures, arrive_ms)
    rows = [visiting.one(screen) for screen in screens]
    counts = Counter("reached" if row["reached"] else "notReached" for row in rows)
    return {"counts": {"listed": len(rows), "reached": counts["reached"], "notReached": counts["notReached"]}, "screens": rows}
