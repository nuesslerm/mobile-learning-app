"""Forward static app events from pinned, loopback browser fixtures."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from functools import lru_cache
import logging
import os
from pathlib import Path
import re
import subprocess
from time import monotonic
from urllib.parse import urlsplit

from .driver import DriverError
from .tracing import _post, ingest_origin


_LOG = logging.getLogger(__name__)
_LEVEL_LINE = re.compile(r"^(debug|info|warn|error): ([a-z0-9_.-]{1,140})(?:\s|$)")
_STATIC_EVENT = re.compile(
    r"\b(?:Logger|logger)\.(?:debug|info|warn|error)\(\s*['\"]([a-z][a-z0-9_]*(?:\.[a-z0-9_-]+)+)['\"]"
)
_CAPTURE_INTERVAL = 30
_BATCH_SIZE = 100


@lru_cache(maxsize=1)
def _event_names():
    repo = Path(__file__).resolve().parents[2]
    command = ["git", "grep", "-IlzE", r"(Logger|logger)\.(debug|info|warn|error)", "--", "frontend", "libraries"]
    try:
        result = subprocess.run(command, cwd=repo, capture_output=True, text=True, timeout=5)
        names = set()
        for source in result.stdout.split("\0"):
            if source.endswith((".ts", ".tsx")) and not any(
                marker in source for marker in ("/__tests__/", "/testing/", ".test.")
            ):
                names.update(_STATIC_EVENT.findall((repo / source).read_text(encoding="utf-8")))
        return names
    except (OSError, UnicodeError, subprocess.SubprocessError):
        _LOG.warning("Could not load static browser fixture log names")
        return set()


def _events(lines, allowed):
    return [match.groups() for row in lines
            if (match := _LEVEL_LINE.match(row)) and match.group(2) in allowed]


def _send(origin, token, events):
    sent = 0
    for start in range(0, len(events), _BATCH_SIZE):
        batch = events[start:start + _BATCH_SIZE]
        if not _post(origin, batch, token):
            break
        sent += len(batch)
    return sent


class FixtureConsole:
    @classmethod
    def open(cls, driver, fixture, run_id):
        url = urlsplit(fixture["reset"])
        if (not run_id or getattr(driver, "platform", None) != "browser"
                or url.hostname not in ("127.0.0.1", "localhost", "::1")
                or os.getenv("WF_FUZZER_APP_LOGS") in ("off", "direct")):
            return None
        origin = ingest_origin(os.getenv("BETTERSTACK_INGEST_HOST", ""))
        token = os.getenv("EXPO_PUBLIC_BETTERSTACK_TOKEN", "")
        if not origin or not token or not (allowed := _event_names()):
            return None
        return cls(driver, fixture["id"], run_id, origin, token, allowed)

    def __init__(self, driver, fixture, run_id, origin, token, allowed):
        self.driver = driver
        self.fixture = fixture
        self.run_id = run_id
        self.origin = origin
        self.token = token
        self.allowed = allowed
        self.seen = Counter(self._read() or [])
        self.pending = []
        self.last_capture = monotonic()
        self.sent = 0
        self.sender = ThreadPoolExecutor(max_workers=1)
        self.job = None

    def _read(self):
        try:
            return _events(self.driver.console_logs() or [], self.allowed)
        except DriverError:
            _LOG.warning("Could not read the browser fixture console")
            return None

    def capture(self, *, final=False):
        now = monotonic()
        if not final and now - self.last_capture < _CAPTURE_INTERVAL:
            return
        self.last_capture = now
        rows = self._read()
        if rows is not None:
            current = Counter()
            timestamp = datetime.now(timezone.utc).isoformat()
            for level, event in rows:
                current[level, event] += 1
                if current[level, event] <= self.seen[level, event]:
                    continue
                self.pending.append({
                    "dt": timestamp, "level": level, "message": event,
                    "source": "fuzzer-browser-console", "runId": self.run_id,
                    "fixture": self.fixture, "app": "mla-tamagui", "platform": "browser",
                })
            self.seen = current
        if self.job is not None and (final or self.job.done()):
            self._receive()
        if self.pending and self.job is None:
            self.job = self.sender.submit(_send, self.origin, self.token, self.pending.copy())

    def _receive(self):
        delivered = self.job.result()
        self.sent += delivered
        del self.pending[:delivered]
        self.job = None

    def close(self):
        try:
            self.capture(final=True)
            if self.job is not None:
                self._receive()
        finally:
            self.sender.shutdown()
        return {"appLogsSent": self.sent, "appLogsPending": len(self.pending)}
