"""Wire filesystem, evidence, and telemetry to the crawl workflow."""

from collections.abc import Callable, Iterable
import fcntl
import json
from pathlib import Path
from time import monotonic
from typing import Any

from ..application.crawl import SCHEMA, Crawl as CrawlWorkflow, graph_path, validate_fixture
from ..application.ports import Document, Trace
from ..domain.action_priority import PriorityIndex
from ..domain.interaction import DriverError
from .app_console import FixtureConsole
from .paths import write_document, read_document
from .projection import Projection
from .tracing import GoalTrace, performance_endpoint, with_run_id
from .validators import Cursor, Validation


class FileCrawlIO:
    document = staticmethod(read_document)

    def load(self, path: Path) -> Document | None:
        return self.document(path) if path.is_file() else None

    def save(self, path: Path, value: Document) -> None:
        write_document(path, value)

    def peers(self, path: Path) -> Iterable[Document]:
        for peer in sorted(path.parent.glob("*.json")):
            if peer != path:
                yield self.document(peer)

    def screenshot(self, path: Path, save: Callable[[Path], object]) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.exists():
            save(path.resolve())

    projection = staticmethod(Projection)
    cursor = staticmethod(Cursor.mark)
    validation = staticmethod(Validation)
    correlate = staticmethod(with_run_id)


class Crawl(CrawlWorkflow):
    def __init__(self, driver: Any, store: Any, fixture: Document, platform: str, build: str, path: Path,
                 previous: Document | None, choose: Any, journey: tuple[str, Path] | None, dataset: Any = None,
                 trace: Trace | None = None, *, priorities: PriorityIndex | None = None) -> None:
        super().__init__(driver, store, fixture, platform, build, path, previous, choose, journey, dataset,
                         trace=trace or GoalTrace(None, platform), io=FileCrawlIO(), priorities=priorities)


def catalog_fixture(path, name):
    catalog = json.loads(path.read_text())
    if not isinstance(catalog, dict) or not isinstance(catalog.get("fixtures"), list):
        raise ValueError("A crawl catalog requires a list of fixtures")
    matches = [fixture for fixture in catalog["fixtures"]
               if isinstance(fixture, dict) and fixture.get("id") == name]
    if len(matches) != 1:
        raise ValueError(f"Expected one fixture named {name!r}")
    return matches[0]


def run(driver, store, fixture, *, platform, build, budget, from_build=None, choose=None,
        destination=None, traversal="bfs", replay_route=None, journey=None, dataset=None, stop_requested=None,
        recover_to: str | None = None, priorities: PriorityIndex | None = None):
    validate_fixture(fixture)
    if traversal not in ("bfs", "dfs", "ranked"):
        raise ValueError("Traversal must be bfs, dfs, or ranked")
    if not build or budget < 1:
        raise ValueError("Supply a build identity and a positive action budget")
    if from_build == build:
        raise ValueError("Compare two different builds")
    path = graph_path(store.directory, fixture, platform, build)
    previous = None
    if from_build:
        source = graph_path(store.directory, fixture, platform, from_build)
        previous = dataset.graph(source.stem) if dataset is not None else None
        if previous is None:
            previous = json.loads(source.read_text())
        if previous.get("schema") != SCHEMA:
            raise ValueError("Unsupported baseline crawl graph schema")
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.with_suffix(".lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise DriverError("crawl", "This fixture and build already have an active crawl") from error
        if dataset is not None and not path.is_file():
            saved = dataset.graph(path.stem)
            if saved is not None:
                write_document(path, saved)
        trace = GoalTrace(performance_endpoint(), platform, fixture=fixture["id"])
        crawler = Crawl(driver, store, fixture, platform, build, path, previous, choose, journey, dataset, trace,
                        priorities=priorities)
        crawler.console = FixtureConsole.open(driver, fixture, trace.run_id)
        started = monotonic()
        replaying = bool(destination or recover_to)
        try:
            with trace.span("replay" if replaying else "crawl") as fields:
                if recover_to:
                    report = crawler.recover_detached(recover_to)
                elif destination:
                    report = crawler.replay(destination, replay_route)
                else:
                    report = crawler.advance(budget, traversal, stop_requested)
                fields["api.outcome"] = "passed" if report.get("journey", {}).get("met", True) else "unmet"
        except DriverError as error:
            trace.flush({"fuzzer.duration": (round((monotonic() - started) * 1000), "ms")})
            if dataset is not None and crawler.graph.get("start"):
                failure = {"ok": False, "error": str(error), "verb": error.verb,
                           "evidence": error.evidence, "durationMs": round((monotonic() - started) * 1000)}
                if recover_to:
                    dataset.record_replay(path.stem, failure)
                else:
                    dataset.save(crawler.graph, store.directory, failure, replay=replaying)
            raise
        finally:
            app_delivery = crawler.console.close() if crawler.console is not None else {}
        elapsed = round((monotonic() - started) * 1000)
        counts = {key: (value, "1") for key, value in report.get("coverage", {}).items()
                  if key in ("states", "attempted", "blocked", "pending")}
        metrics = {f"ui.crawl.{key}": parts for key, parts in counts.items()}
        metrics["fuzzer.duration"] = (elapsed, "ms")
        delivery = trace.flush(metrics)
        if delivery is not None:
            report["telemetry"] = {**delivery, **app_delivery}
        if dataset is not None:
            dataset.save(crawler.graph, store.directory, {
                **report, "ok": report.get("journey", {}).get("met", True),
                "durationMs": elapsed,
            }, replay=replaying)
        return report
