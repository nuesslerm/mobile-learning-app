"""Read and write crawl data through the project's SQLite store."""

from contextlib import closing
import json
from pathlib import Path
import sqlite3
import subprocess

from . import checkpoints, coverage, image_archive, repository_artifact
from .crawl_document import document, encode


class Dataset:
    def __init__(self, wf, database):
        self.wf = wf
        self.database = database.resolve()
        self.database.parent.mkdir(parents=True, exist_ok=True)

    def send(self, requests):
        try:
            proc = subprocess.run(
                [self.wf, "fuzzer", "_dataset-store", str(self.database)],
                input="".join(encode(request) + "\n" for request in requests),
                text=True,
                capture_output=True,
                timeout=300,
            )
        except subprocess.TimeoutExpired as error:
            raise ValueError("The fuzzer SQLite store timed out") from error
        replies = [json.loads(line) for line in proc.stdout.splitlines()]
        problem = next((reply["error"] for reply in replies if not reply["ok"]), None)
        if proc.returncode or problem or len(replies) != len(requests):
            raise ValueError(problem or proc.stderr.strip() or "Crawl store returned an incomplete response")
        return [reply["result"] for reply in replies]

    def graph(self, crawl):
        result, = self.send([{"operation": "graph", "crawl": crawl}])
        return json.loads(result["graph"]) if result["graph"] is not None else None

    def observation(self, digest):
        if not self.database.is_file():
            return None
        with sqlite3.connect(self.database.as_uri() + "?mode=ro", uri=True) as db:
            row = db.execute("SELECT hierarchy FROM observations WHERE digest = ?", (digest,)).fetchone()
        return json.loads(row[0]) if row else None

    def journey(self, crawl, name):
        result, = self.send([{"operation": "journey", "crawl": crawl, "name": name}])
        for path in result["paths"]:
            if path["completion"] is not None:
                path["completion"] = json.loads(path["completion"])
        return result

    def compare_journey(self, scopes, name):
        requests = []
        for crawl in scopes:
            requests.extend([{"operation": "graph", "crawl": crawl},
                             {"operation": "journey", "crawl": crawl, "name": name}])
        replies = self.send(requests)
        builds = []
        for graph_reply, path_reply in zip(replies[::2], replies[1::2]):
            if graph_reply["graph"] is None:
                raise ValueError("Both builds must have a stored crawl for this fixture")
            graph = json.loads(graph_reply["graph"])
            paths = [path_metrics(graph, path) for path in path_reply["paths"]]
            builds.append({"build": graph["build"], "fixture": graph["fixture"], "paths": paths})
        return {"journey": name, "builds": builds}

    def save(self, graph, store, report, *, replay=False):
        batch = [{"operation": "save", "document": document(graph, store)}]
        run = {"kind": "replay" if replay else "crawl",
               "verdict": "pass" if report["ok"] else "fail",
               "durationMs": report["durationMs"], "report": encode(report), "recordings": []}
        batch.append(run_request(batch[0]["document"]["identity"]["id"], run))
        self.send(batch)

    def link_artifact(self, repository, artifact_id, run):
        location = repository_artifact.locator(repository, artifact_id)
        with repository_artifact.download(location) as archive:
            receipt = image_archive.verify(archive)
        registered = {"id": location, "sha256": receipt["sha256"], "bytes": receipt["archiveBytes"],
                      "run": run, "images": receipt["images"]}
        self.send([{"operation": "archive", "archive": registered}])
        return {"artifact": location, "sha256": receipt["sha256"], "images": len(receipt["images"])}

    def screenshot(self, crawl, fingerprint, output):
        result, = self.send([{"operation": "image", "crawl": crawl, "fingerprint": fingerprint}])
        reference = result["reference"]
        if reference is None:
            raise ValueError("No verified screenshot artifact matches that screen")
        with repository_artifact.download(reference["artifact"]) as archive:
            if image_archive.verify(archive)["sha256"] != reference["archiveSha256"]:
                raise ValueError("The downloaded archive no longer matches its SQLite reference")
            image_archive.extract(archive, reference["image"], output)
        return {**reference, "path": str(output.resolve())}

    def compact_archive(self, archives, output):
        captures = {}
        try:
            with closing(sqlite3.connect(self.database.as_uri() + "?mode=ro", uri=True)) as db:
                for source, digest in db.execute("""
                    SELECT DISTINCT screenshot, screenshot_sha256 FROM snapshots WHERE screenshot IS NOT NULL
                """):
                    previous = captures.get(source)
                    if previous and digest and previous != digest:
                        raise ValueError(f"SQLite refers to multiple versions of screenshot {source}")
                    captures[source] = digest or previous
                for source, in db.execute("""
                    SELECT before_screenshot FROM transitions WHERE before_screenshot IS NOT NULL
                    UNION SELECT after_screenshot FROM transitions WHERE after_screenshot IS NOT NULL
                """):
                    captures.setdefault(source, None)
        except sqlite3.Error as error:
            raise ValueError(f"Could not read screenshot references from SQLite: {error}") from error
        return image_archive.compact(archives, captures, output)

    def import_stores(self, stores):
        graph_count = 0
        imported = 0
        runs = 0
        for source in stores:
            paths = sorted((source / "crawls").glob("*.json"))
            if not paths:
                raise ValueError(f"No crawl graphs in {source}")
            graph_count += len(paths)
            for path in paths:
                graph = read_json(path)
                batch = [{"operation": "save", "document": document(graph, source),
                          "import": checkpoints.stable_key(graph)}]
                if (source / "report.json").is_file():
                    batch.extend(legacy_runs(source, path.stem))
                results = self.send(batch)
                imported += int(results[0]["saved"])
                runs += len(batch) - 1
        return {"graphs": graph_count, "imported": imported, "runReceipts": runs}


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def path_metrics(graph, path):
    steps = path["steps"]
    completion = json.loads(path["completion"]) if path["completion"] else None
    route = [{"screen": step["source"], "target": step["action"], "nextScreen": step["destination"]}
             for step in steps]
    unavailable = {(screen, action): 2 for screen, actions in graph["blocked"].items() for action in actions}
    shortest = next((len(known) for screen, known, _ in coverage.walks(graph["screens"], graph["start"], unavailable)
                     if screen == path["destination"]), None)
    receipts = [record for batch in graph.get("journeyReplays", {}).values() for record in batch
                if record["name"] == path["name"] and record["route"] == route]
    last_verified = next((record for record in reversed(receipts) if record["met"]
                          and record.get("checks") == (completion or {}).get("checks")), None)
    recorded_ms = []
    blocked = []
    for index, step in enumerate(steps):
        source, action, destination = step["source"], step["action"], step["destination"]
        record = graph["screens"].get(source, {}).get(action, {}).get(destination, {})
        recorded_ms.append(record.get("durationMs"))
        issue = graph["blocked"].get(source, {}).get(action)
        if issue:
            blocked.append({"step": index, "reason": issue})
    duration = last_verified["pathDurationMs"] if last_verified else None
    replay_deviations = [receipt for receipt in receipts if not receipt["met"]]
    return {**path, "completion": completion,
            "actionCount": len(steps), "shortestActions": shortest,
            "detourActions": len(steps) - shortest if shortest is not None else None,
            "timeToCompletionMs": duration,
            "recordedActionMs": sum(recorded_ms) if all(ms is not None for ms in recorded_ms) else None,
            "blockedSteps": blocked, "replayDeviations": replay_deviations}


def run_request(crawl, run, known_id=None):
    return {"operation": "run", "crawl": crawl,
            "run": {"id": known_id or checkpoints.stable_key([crawl, run]), **run}}


def legacy_runs(source, crawl):
    report = read_json(source / "report.json")
    if Path(report.get("graph", "")).stem != crawl:
        return []
    publication = source / "published.json"
    bundle = read_json(publication).get("runId") if publication.is_file() else None
    files = [{"file": Path(filename).name, "bundle": bundle} for filename in report.get("recordings", [])]
    duration = report.get("durationS")
    run = {"kind": "crawl", "verdict": report.get("verdict", "unknown"),
           "durationMs": round(duration * 1000) if duration is not None else None,
           "report": encode(report), "recordings": files}
    requests = [run_request(crawl, run, bundle)]
    failed_replay = report.get("replayError")
    if str(report.get("error", "")).startswith("replay:"):
        failed_replay = {"error": report["error"], "route": report.get("deepestFlow", [])}
    if report.get("replay") or failed_replay:
        replay = {"kind": "replay", "verdict": "pass" if report.get("replay") else "fail",
                  "durationMs": None, "report": encode(report.get("replay") or failed_replay),
                  "recordings": files}
        requests.append(run_request(crawl, replay, f"{bundle}:replay" if bundle else None))
    return requests
