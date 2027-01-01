"""Where a visit to the listed screens reads its list and keeps what it saw."""

from collections.abc import Callable
from pathlib import Path
import re
from typing import Any

from ..application import targets
from ..application.crawl import validate_reset
from ..application.ports import Document
from .paths import read_document, write_document

LIST_SCHEMA = "ui-screens/1"


class FileCaptures:
    def __init__(self, directory: Path) -> None:
        self.directory = directory

    def save(self, screen: str, observation: object, records: dict[str, tuple[str, Callable[[str], object]]], /) -> Document:
        elements = self.directory / f"{screen}.json"
        write_document(elements, observation)
        saved: Document = {"elements": elements.name}
        for name, (extension, write) in records.items():
            file = self.directory / f"{screen}.{extension}"
            file.unlink(missing_ok=True)
            write(str(file.resolve()))
            saved[name] = file.name
        return saved


def _arrive_ms(fixture: Document) -> int:
    limit = fixture.get("arriveMs", targets.ARRIVE_MS)
    if type(limit) is not int or not 0 < limit <= 120_000:
        raise ValueError("arriveMs must be between 1 and 120000")
    return limit


def run(driver: Any, listed: Path, fixture: Document, *, store: Path, platform: str, build: str) -> Document:
    """Visit the screens, and leave the report beside the captures; the caller gets the counts and what was not reached."""
    validate_reset(fixture)
    screens = read_document(listed)
    if screens.get("schema") != LIST_SCHEMA:
        raise ValueError(f"{listed} is not a screen list; write one with `wf ui chart --out`")
    directory = store / "targets" / f"{platform}-{re.sub(r'[^A-Za-z0-9._-]', '-', build)}"
    directory.mkdir(parents=True, exist_ok=True)
    report = targets.visit(driver, screens["screens"], reset=fixture["reset"],
                           captures=FileCaptures(directory), arrive_ms=_arrive_ms(fixture))
    out = directory / "report.json"
    write_document(out, {"schema": "ui-targets/1", "platform": platform, "build": build, **report})
    return {"report": str(out.resolve()), "counts": report["counts"],
            "notReached": [{key: row[key] for key in ("id", "name", "reason")} for row in report["screens"] if not row["reached"]]}
