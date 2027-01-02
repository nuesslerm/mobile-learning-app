"""Reader experiment composition root, called by wf rca experiment."""

from collections.abc import Callable
import json
import os
import tempfile
import time
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
CORE = ROOT / "backend/remote-chat-agent/service-core"
REGISTRY = CORE / "experiments"
sys.path.insert(0, str(ROOT))
from libraries.evaluation.python.timing import observe
from libraries.evaluation.python.plan import digest, encode, require, resolve

MODELS: dict[str, dict] = {
    key: dict(subscription=sub, efforts=["low", "medium", "high"], ms=ms, tokens=tokens)
    for key, sub, ms, tokens in [
        ("claude-sonnet-5-5", "claude", 14180, 18775),
        ("gpt-6.2-sol", "codex", 24540, 26939),
        ("gpt-6.3-astra", "codex", 24540, 26939),
    ]
}


def load(path: Path) -> dict:
    return json.loads(path.read_bytes())


def catalog() -> dict:
    base = ROOT / "docs/plans/rca-reader/captures"
    records = load(base / "pilot.json")["cases"] + load(base / "expanded/cases.json")
    return {
        r["id"]: r["category"]
        for r in records
        if r["category"].lower()
        in {
            "leetcode",
            "competitive",
            "competitive programming",
            "google docs",
            "notes",
        }
    }


def registry() -> dict:
    prompts = {}
    for item in load(REGISTRY / "prompts.json"):
        key = item["id"] + "@" + item["version"]
        require(key not in prompts and item["template"], "invalid prompt")
        sources = [
            CORE / "src/domain/problem.rs",
            CORE / "src/domain/problem/desktop.rs",
            CORE / "src/application/problems" / item["builder"],
        ]
        schemas = [load(REGISTRY / item[k]) for k in ("inputSchema", "outputSchema")]
        item["digest"] = digest([item, schemas, [f.read_text() for f in sources]])
        prompts[key] = item
    return prompts


def manifest(path: Path) -> dict:
    result = resolve(
        load(path), load(REGISTRY / "pipelines.json"), registry(), MODELS, catalog()
    )
    result["revision"] = subprocess.check_output(
        ["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True
    ).strip()
    return result


def build() -> Path:
    service = CORE.parent
    subprocess.run(
        [
            os.environ["WF_RUST_BUILD_TOOL"],
            "build",
            "--locked",
            "-j",
            "2",
            "-p",
            "rca-service",
            "--example",
            "reader_experiment",
        ],
        cwd=service,
        check=True,
    )
    metadata = json.loads(
        subprocess.check_output(
            [
                os.environ["WF_RUST_BUILD_TOOL"],
                "metadata",
                "--no-deps",
                "--format-version=1",
            ],
            cwd=service,
        )
    )
    return Path(metadata["target_directory"]) / "debug/examples/reader_experiment"


def invoke(binary: Path, payload: dict, directory: Path, on_event: Callable | None = None) -> dict:
    start = time.monotonic_ns()
    rows = []
    env = {"PATH": os.defpath}
    if payload["stage"].get("admission"):
        env = {
            k: os.environ[k]
            for k in ("PATH", "HOME", "USER", "LANG", "TMPDIR", "SHELL")
            if k in os.environ
        }
        env["RCA_ADMISSION"] = payload["stage"]["admission"]
    with subprocess.Popen(
        [binary],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env=env,
    ) as child:
        if child.stdin is None or child.stdout is None:
            raise OSError("no stream")
        child.stdin.write(encode(payload).encode())
        child.stdin.close()
        for line in child.stdout:
            rows.append(
                dict(json.loads(line), ms=(time.monotonic_ns() - start) // 1000000)
            )
            if on_event is not None:
                on_event(rows[-1])
    receipts = [row["id"] for row in rows if row["event"] == "receipt"]
    require(len(receipts) == 1, "expected one native invocation")
    receipt = receipts[0]
    (directory / (receipt + ".jsonl")).write_text(
        "".join(encode(r) + "\n" for r in rows)
    )
    body = load(directory / (receipt + ".json"))
    stage = payload["stage"]
    require(
        body["model"] == stage["model"] and body["effort"] == stage["effort"],
        "settings mismatch",
    )
    require(body["invocation"] == receipt, "receipt mismatch")
    events = [row["event"] for row in rows]
    response = rows[-1]
    measured = [r for r in rows if r["event"] == "consumption"]
    usage = (measured[-1]["usage"] if measured else None) or {}
    tokens = usage.get("totalTokens")
    if usage.get("output_tokens") is not None:
        tokens = sum(
            usage.get(k, 0) or 0
            for k in (
                "input_tokens",
                "output_tokens",
                "cache_creation_input_tokens",
                "cache_read_input_tokens",
            )
        )
    identities = sorted({r["model"] for r in rows if r["event"] == "identity"})

    ok = child.returncode == 0 and response["event"] == "final"
    return dict(
        status="complete" if ok else "failed",
        verdict="pass" if ok and not response.get("missing") else "fail",
        text=response.get("text", ""),
        start=start,
        end=time.monotonic_ns(),
        events=events,
        tokens=tokens,
        usage=usage,
        reportedCost=measured[-1].get("reportedCost") if measured else None,
        providerTurns=measured[-1].get("turns") if measured else None,
        identities=identities,
        code=response.get("code"),
        missing=response.get("missing"),
        windows=[r["window"] for r in rows if r["event"] == "quota"],
        usableMs=next(
            (r["ms"] for r in rows if r["event"] == "parsed" and r["code"]), None
        ),
        timing=observe(
            rows,
            stage.get("checkpoints", [10, 20, 30, 45, 60, 90]),
            bool(stage.get("clock")),
        ),
        receipt=receipt,
        model=stage["model"],
        effort=stage["effort"],
    )


def smoke(capture: Path, answer: Path, private: Path) -> dict:
    from libraries.evaluation.python.execute import execute

    directory = Path(tempfile.mkdtemp(dir=private.resolve()))
    recorded = answer.read_text().splitlines(True)
    request = load(capture)
    require(
        len(recorded) > 1
        and request["sources"][0]["desktop"]["ax"]
        and request["sources"][0]["image"],
        "expected a recorded hybrid input and multiline reply",
    )
    binary = build()
    prompts = registry()
    graphs = load(REGISTRY / "pipelines.json")
    screen = load(REGISTRY / "screen.json")
    reports = {}

    def replay(
        stage: dict, parents: dict, full: bool = False, failure: bool = False
    ) -> dict:
        upstream = (
            encode({key: v["text"] for key, v in parents.items()}) if parents else ""
        )
        call = dict(
            model=stage["model"],
            effort=stage["parameters"]["effort"],
            replay=str(directory),
            template=prompts[stage["prompt"]]["template"],
            upstream=upstream,
            recorded=recorded,
            failure=failure,
            fast=stage["parameters"].get("fast"),
        )
        result = invoke(
            binary, dict(capture=request, stage=call, end_to_end=full), directory
        )
        body = load(directory / (result["receipt"] + ".json"))
        parts = body["parts"]
        wire = body["wire"]
        is_claude = stage["subscription"] == "claude"
        if not is_claude:
            require(
                wire["params"].get("serviceTier") == ("fast" if call["fast"] else None),
                "unexpected Codex service tier",
            )
        sent = wire["message"]["content"] if is_claude else wire["params"]["input"]
        require(
            sent[0]["text"] == parts[0]["text"] and upstream in sent[0]["text"],
            "upstream mismatch",
        )
        url = parts[1]["url"]
        require(
            (
                sent[1]["source"]["data"] == url.split(",")[1]
                if is_claude
                else sent[1]["url"] == url
            ),
            "missing image",
        )
        if not failure:
            require(
                result["status"] == "complete"
                and body["response"] == "".join(recorded),
                "incomplete reply",
            )
            events = result["events"]
            key = "reader" if full else "parsed"
            require(
                events.count("delta") == len(recorded)
                and events.index(key) < len(events) - 1,
                "no incremental parse",
            )
        return result

    base = manifest(REGISTRY / "screen.json")["candidates"]
    full = replay(base[0]["stages"][0], {}, True)
    sol = base[3]["stages"][0]
    failure = replay(
        dict(sol, parameters=dict(sol["parameters"], fast=True)), {}, False, True
    )
    require(failure["status"] == "failed", "provider failure concealed")
    for name in graphs:
        spec = dict(screen, pipeline=name)
        if name == "checked":
            stages = graphs[name]
            stages[1].update(model="gpt-6.2-sol", parameters=dict(effort="high"))
            stages.append(
                dict(
                    stages[2],
                    id="review",
                    depends=["consistency"],
                    inputs=["$capture", "consistency"],
                    when=dict(stage="consistency", result="pass"),
                )
            )
            stages.append(
                dict(
                    stages[2],
                    id="repair",
                    depends=["consistency"],
                    inputs=["$capture", "consistency"],
                    prompt="repair@1.0.0",
                    when=dict(stage="consistency", result="fail"),
                )
            )
        resolved = resolve(spec, graphs, prompts, MODELS, catalog())["candidates"][0]
        results = execute(resolved["stages"], replay)
        if name == "checked":
            require(
                results["review"]["status"] == "complete"
                and results["repair"]["status"] == "skipped"
                and results["explanation"]["effort"] == "high",
                "condition or override",
            )
        for stage in resolved["stages"]:
            row = results[stage["id"]]
            if row["status"] == "complete":
                require(
                    all(results[p]["end"] <= row["start"] for p in stage["depends"]),
                    "dependency violation",
                )
        if name in ("parallel", "checked", "planned"):
            pair = [results[k] for k in ("solution", "explanation")]
            require(
                max(r["start"] for r in pair) < min(r["end"] for r in pair),
                "no overlap",
            )
        reports[name] = {k: v["status"] for k, v in results.items()}
    return dict(
        live=0,
        readerUpdates=full["events"].count("reader"),
        nativeDeltas=len(recorded),
        replays=len(list(directory.glob("*.json"))),
        failure=failure["status"],
        graphs=reports,
    )


def timing(capture: Path, answer: Path, private: Path) -> dict:
    directory = Path(tempfile.mkdtemp(dir=private.resolve()))
    request = load(capture)
    source = answer.read_text()
    first, rest = source.split("## Code", 1)
    binary = build()
    stage = dict(
        model="gpt-6.2-sol",
        effort="low",
        template="{reader}",
        upstream="",
        replay=str(directory),
        recorded=[first, "## Code" + rest],
        clock=[1000, 90000],
    )
    finished = invoke(
        binary, dict(capture=request, stage=stage, end_to_end=True), directory
    )
    marks = finished["timing"]["checkpoints"]
    require(
        finished["status"] == "complete"
        and finished["verdict"] == "pass"
        and finished["timing"]["finalMs"] == 90000
        and marks[-1]["status"] == "final",
        "late answer discarded",
    )
    require(
        all(s["status"] == "pending" and s["chars"] == len(first) for s in marks[:-1])
        and marks[3]["stalled"],
        "retroactive credit or missed stall",
    )
    stopped = invoke(
        binary,
        dict(capture=request, stage={**stage, "cancel": True}, end_to_end=False),
        directory,
    )
    require(
        stopped["timing"]["terminal"] == "cancelled"
        and stopped["timing"]["finalMs"] is None,
        "cancel classified as completion",
    )
    correction = observe(
        [
            dict(event="delta", ms=1000, text="wrong"),
            dict(event="correction", ms=46000, text="right"),
            dict(event="final", ms=47000),
        ],
        [30, 45, 60],
    )
    require(
        [m["contentHash"] for m in correction["checkpoints"]]
        == [digest("wrong"), digest("wrong"), digest("right")],
        "late correction credited early",
    )
    return dict(
        live=0,
        lateCorrection="only at 60s",
        checkpoints=[(s["second"], s["status"], s["chars"]) for s in marks],
        stalledAt45=marks[3]["stalled"],
        finalScore=finished["verdict"],
        cancelled=stopped["timing"]["terminal"],
    )


def budget_check(private: Path) -> dict:
    from concurrent.futures import ThreadPoolExecutor
    import threading
    from libraries.evaluation.python.ledger import Ledger

    root = Path(tempfile.mkdtemp(dir=private.resolve()))
    db = Ledger(root)
    models = manifest(REGISTRY / "screen.json")["candidates"]
    sol, astra, sonnet = [models[i]["stages"][0] for i in [3, 6, 0]]

    def reserve(key: str, stage: dict, windows: list, phase: str = "routine") -> dict:
        return db.admit(
            phase,
            digest(key),
            stage,
            1 if phase == "routine" else 3,
            {"claude": 40, "codex": 40},
            windows,
            MODELS[stage["model"]]["tokens"],
            dict(fixture=True),
        )

    # Given the second window is at the projected reserve, both model names must stop.
    windows = [dict(remaining=85, projected=2), dict(remaining=41, projected=2)]
    denied = [reserve(m["model"], m, windows)["status"] for m in (sol, astra)]
    require(denied == ["reserve", "reserve"], "shared reserve violated")
    # When two subscriptions compete for one admission, only one dispatch may begin.
    barrier = threading.Barrier(2)

    def race(stage: dict) -> dict:
        barrier.wait(timeout=10)
        return reserve(stage["model"], stage, [])

    with ThreadPoolExecutor(2) as pool:
        outcomes = list(pool.map(race, [sol, sonnet]))
    require(
        sorted(r["status"] for r in outcomes) == ["admitted", "cap"], "double dispatch"
    )
    winner = next(r for r in outcomes if r["status"] == "admitted")
    require(winner["quota"] == "quota unknown", "unknown telemetry concealed")
    result = dict(status="complete", tokens=123, text="fixture", verdict="pass")
    db.finish(winner["key"], result)
    # A worker exits after admission. The next open must charge the lost turn exactly once.
    probe = """import sys,os,json
from pathlib import Path
sys.path.insert(0,sys.argv[1])
from libraries.evaluation.python.ledger import Ledger
from libraries.evaluation.python.plan import digest
r=Ledger(Path(sys.argv[2])).admit('exploration',digest('lost'),json.loads(sys.argv[3]),3,{'codex':40,'claude':40},[],26939,{})
os._exit(0 if r['status']=='admitted' else 1)
"""
    subprocess.run(
        [sys.executable, "-I", "-B", "-c", probe, str(ROOT), str(root), encode(sol)],
        check=True,
    )
    db = Ledger(root)
    require(
        reserve("lost", sol, [], "exploration")["status"] == "interrupted",
        "lost charge",
    )
    require(reserve("later", sonnet, [])["status"] == "cap", "budget reset")
    pair = [
        reserve(
            stage["model"] + "-active",
            stage,
            [dict(remaining=80, projected=1)],
            "exploration",
        )
        for stage in [sol, sonnet]
    ]
    require(
        all(r["status"] == "admitted" for r in pair),
        "independent subscriptions blocked",
    )
    for item in pair:
        db.finish(item["key"], result)
    # Given the decision ledger, when attempts fail or a process restarts, then the final reserve remains usable exactly once.
    from libraries.evaluation.python.ledger import BUDGET
    decision = root / "decision"
    for phase, cap in BUDGET.items():
        for i in range(cap + 1):
            db = Ledger(decision)
            key = digest([phase, i])
            slot = db.admit(phase, key, sol, cap, {"codex": 40}, [], 1, {})
            if i == cap:
                require(slot["status"] == "cap", "protected allowance spent")
            else:
                require(slot["status"] == "admitted", "missing decision slot")
                db.finish(key, dict(status="failed"))
    return dict(
        decision=BUDGET,
        live=0,
        sharedReserve=denied,
        competingWorkers=[r["status"] for r in outcomes],
        routine=db.summary("routine"),
        exploration=db.summary("exploration"),
    )


def reuse_check(capture: Path, answer: Path, private: Path) -> dict:
    from libraries.evaluation.python.execute import execute
    from libraries.evaluation.python.ledger import Ledger, fingerprint

    directory = Path(tempfile.mkdtemp(dir=private.resolve()))
    db = Ledger(directory)
    source = load(capture)
    answer_text = answer.read_text()
    binary = build()
    prompts = registry()
    graphs = load(REGISTRY / "pipelines.json")
    screen = load(REGISTRY / "screen.json")
    spec = dict(screen, pipeline="checked")

    def run() -> dict:
        stages = resolve(spec, graphs, prompts, MODELS, catalog())["candidates"][0][
            "stages"
        ]

        def replay(stage: dict, parents: dict) -> dict:
            current = dict(stage)
            if stage["id"] == "explanation":
                current.update(model="gpt-6.2-sol", subscription="codex")
            key = fingerprint(
                current,
                [digest(source)],
                parents,
                1,
                dict(contract="1.1.0", playback=digest(answer_text)),
            )
            admitted = db.admit(
                "routine",
                key,
                current,
                12,
                screen["reserve"],
                [],
                0,
                dict(fixture=True),
            )
            if admitted["status"] != "admitted":
                return admitted
            call = dict(
                model=current["model"],
                effort=current["parameters"]["effort"],
                replay=str(directory),
                template=prompts[current["prompt"]]["template"],
                upstream=encode({k: v["text"] for k, v in parents.items()}),
                recorded=answer_text.splitlines(True),
            )
            result = invoke(
                binary, dict(stage=call, capture=source, end_to_end=False), directory
            )
            return db.finish(key, result)

        return execute(stages, replay)

    # Given a saved solution and explanation, when only explanation guidance changes
    baseline = run()
    require(
        all(v["status"] == "complete" for v in baseline.values()), "missing baseline"
    )
    db = Ledger(directory)
    prompt = prompts["explanation@1.0.0"]
    prompt["template"] += " Use one concrete example."
    prompt["digest"] = digest(prompt)
    changed = run()
    for name in ("solution", "explanation", "consistency"):
        row = changed[name]
        same = name == "solution"
        require(
            row["reused"] == same
            and (row["receipt"] == baseline[name]["receipt"]) == same,
            "invalid reuse",
        )
        require(("timing" not in row) == same, "cached latency credited")
    # Then rerunning only a deterministic validator consumes no further calls.
    before = db.summary("routine")
    saved = load(directory / (changed["solution"]["key"] + ".json"))
    require(
        saved["text"] == answer_text and db.summary("routine") == before,
        "invalid validator input",
    )
    again = run()
    require(
        all(v["reused"] for v in again.values()) and db.summary("routine") == before,
        "repeat charged",
    )
    key = fingerprint({}, [digest(source)], {}, 1, {})
    require(
        key != fingerprint({}, [digest(source)], {}, 2, {})
        and key != fingerprint({}, [digest(source), "revision"], {}, 1, {}),
        "unmatched history reused",
    )
    return dict(
        live=0,
        baseline=len(baseline),
        reused=[k for k, v in changed.items() if v["reused"]],
        rerun=[k for k, v in changed.items() if not v["reused"]],
        validatorCalls=0,
        savedReplayCalls=sum(row["calls"] for row in before),
        cachedLatency=False,
    )


def historical_report() -> dict:
    from libraries.evaluation.python.score import historical

    captures = ROOT / "docs/plans/rca-reader/captures"
    quality = captures / "quality"
    observations = dict(
        solo=load(quality / "single-solver.json"),
        matrix=load(quality / "python.json"),
        designs=load(quality / "attempts.json"),
        routes={r["id"]: r["steps"] for r in load(captures / "expanded/cases.json")},
        visual=load(REGISTRY / "vision-review.json"),
        review=(captures / "journeys/review/README.md").read_text(),
    )
    return historical(observations)


def dashboard(
    directory: Path, study: Path | None = None, *, include_answers: bool = False
) -> dict:
    require((directory / "trends.html").is_file(), "publish a Reader catalog first")
    cases = load(ROOT / "docs/plans/rca-reader/captures/quality/single-solver.json")
    cards = {r["id"]: r["card"] for r in historical_report()["results"]}
    rows = [
        dict(
            id=r["key"],
            model=r["model"],
            effort=r["mode"],
            pipeline="Combined",
            prompt="Archived",
            variant="AX",
            task=r["case"],
            match=digest([r["sha"], 1, 1]),
            card=cards[r["key"]],
            first=r.get("first"),
        )
        for r in cases
    ]
    for path in sorted(directory.glob("run-*/replay.json")):
        run = load(path)
        sample = run.get("sample") or {}
        for span in run["spans"]:
            if span["kind"] != "model" or not span.get("requestId"):
                continue
            rows.append(
                dict(
                    id=span["requestId"],
                    run=run["id"],
                    receipt=span["requestId"],
                    start=span["startMs"],
                    model=span["name"].split(" · ")[0],
                    effort="Unknown",
                    pipeline="Reader",
                    prompt="Archived",
                    task=sample.get("task"),
                    variant=sample.get("mode"),
                    card=dict(
                        step=sample.get("step"),
                        correctness=None,
                        completionMs=span["endMs"] - span["startMs"],
                    ),
                )
            )
    linked = len(rows) - len(cases)
    published = []
    if study:
        sys.path.insert(0, str(Path(__file__).parent))
        import experiment_live

        report = experiment_live.run(
            sys.modules[__name__],
            ["results", str(study)],
            include_answers=include_answers,
        )
        published = report["rows"]
        prompts = registry()
        for row in published:
            receipt = row.get("receipt")
            if not receipt:
                continue
            clip = (directory / "clips" / (receipt + ".mp4")).is_file()
            if clip:
                row["clip"] = True
            if include_answers or clip:
                row["reviews"] = [
                    {
                        k: entry[k]
                        for k in ("reason", "identity", "diagram", "glanceable", "pass")
                    }
                    for entry in report["judgments"]
                    if entry["target"] == receipt and not entry["rerender"]
                ]
                for entry in report["judgments"]:
                    if entry["target"] == receipt and entry["rerender"]:
                        row["rerender"] = {
                            k: entry[k]
                            for k in (
                                "reason",
                                "identity",
                                "diagram",
                                "glanceable",
                                "pass",
                            )
                        }
                if "rerender" in row:
                    updated = directory / "clips" / (receipt + "-updated")
                    row["rerender"]["frames"] = include_answers and all(
                        updated.with_name(updated.name + suffix).is_file()
                        for suffix in ("-compact.png", "-expanded.png")
                    )
                    row["rerender"]["clip"] = updated.with_suffix(".mp4").is_file()
            if clip and row["reviews"]:
                row["review"] = row["reviews"][-1]["reason"]
            if include_answers:
                prompt = prompts.get(row["prompt"].split(" ")[0])
                if prompt:
                    addition = prompt["template"].removeprefix("{reader}").strip()
                    # The shared Reader builder can change independently of the experiment suffix.
                    if prompt["digest"] == row["promptHash"] or (
                        addition
                        and (study / (receipt + ".json")).is_file()
                        and addition
                        in load(study / (receipt + ".json"))["parts"][0]["text"]
                    ):
                        row["instruction"] = addition
                if all(
                    (directory / "clips" / (receipt + "-preview" + suffix)).is_file()
                    for suffix in (".mp4", "-compact.png", "-expanded.png")
                ):
                    row["preview"] = True
                row["frames"] = all(
                    (directory / "clips" / (receipt + suffix)).is_file()
                    for suffix in ("-compact.png", "-expanded.png")
                )
        rows = published + rows
    with tempfile.NamedTemporaryFile(dir=directory, delete=False) as out:
        out.write(encode(dict(version=1, rows=rows)).encode())
    Path(out.name).replace(directory / "experiments.json")
    return dict(live=0, archived=len(cases), linked=linked, measured=len(published))


def decision_check(private: Path) -> dict:
    from libraries.evaluation.python.decision import Decisions, propose
    from libraries.evaluation.python.ledger import Ledger

    private.mkdir(parents=True, exist_ok=True)
    ledger = Ledger(Path(tempfile.mkdtemp(dir=private)))
    before = dict(prompt="combined-v1", model="recorded")
    db = Decisions(ledger, before)
    outcomes = {}

    def trial(label: str, expected: str, stop: str | None = None) -> None:
        # Given a registered change, when both steps arrive, then eligibility precedes speed.
        after = dict(before, prompt=label)
        plan = propose(
            before,
            after,
            "A shorter example instruction can reduce latency without dropping the new constraint.",
            ["flight-1", "flight-2"],
        )
        key = db.register(plan)
        rows = []
        for step, match in enumerate(plan["window"], 1):
            for side in ["before", "after"]:
                fast = side == "after" and label not in ("tie", "tie-again")
                card = dict(
                    correctness=True,
                    generated=True,
                    structure=True,
                    beginner=True,
                    step=step,
                    retained=True,
                    applied=True,
                    usableMs=8000 if fast else 14000,
                    completionMs=16500 if fast else 25000,
                )
                rows.append(
                    dict(
                        match=match, config=side, identity=digest(plan[side]), card=card
                    )
                )
        if label == "partial":
            rows.pop()
        if label == "lost":
            rows[-1]["card"].update(retained=False, correctness=False)
        if label == "unknown":
            rows[-1]["card"]["beginner"] = None
        if label == "ranking":
            rows[-1]["exploratory"] = True
        result = db.decide(key, rows, 0 if label == "partial" else 4)
        require(result["reason"] == expected and result["stop"] == stop, label)
        require(
            result["active"] == (after if expected == "promote" else before),
            "selection",
        )
        require(
            Decisions(ledger, before).decide(key, rows, 0) == result,
            "restart changed decision",
        )
        outcomes[label] = [expected, stop]

    trial("tie", "no meaningful gain")
    trial("tie-again", "no meaningful gain", "plateau")
    trial("partial", "insufficient matches", "budget")
    trial("lost", "failed regression gate", "plateau")
    trial("unknown", "missing required score", "plateau")
    trial("ranking", "ineligible observation", "plateau")
    trial("shorter", "promote", "objectives")
    restored = Decisions(ledger, before).rollback()
    require(restored == before, "restore")
    return dict(live=0, scenarios=outcomes, restored=restored)


def main(args: list[str]) -> dict:
    os.umask(0o077)
    if len(args) == 2 and args[0] == "confirm":
        import hashlib
        from libraries.evaluation.python.decision import confirm

        base = ROOT / "docs/plans/rca-reader/benchmarks"
        pin = (base / "finalist.json").read_bytes()
        candidate = json.loads(pin)
        evidence = load(Path(args[1]))
        require(
            evidence["frozen"] == hashlib.sha256(pin).hexdigest(), "different finalist"
        )
        families = load(base / "families.json")
        assignments = {
            f["id"]: candidate["candidates"][candidate["route"][f["category"]]]
            for f in families if f["split"] == "verification"
        }
        policy = load(base / "window.json")
        models = {policy["incumbent"][k] for k in ("primary", "alternate")}
        for pair in evidence["pairs"]:
            chosen = assignments[pair["before"]["family"]]
            calls = pair["after"]["calls"]
            require(
                len(calls) == 1
                and calls[0]["model"] == chosen["model"]
                and calls[0]["parameters"]["effort"] == chosen["effort"]
                and all(c["model"] in models for c in pair["before"]["calls"]),
                "different assignment",
            )
            for key, expected in [
                ("renderer", candidate["renderer"]),
                ("target", candidate["target"]),
                ("checker", candidate["familyChecker"]),
            ]:
                require(pair["before"][key] == expected, "different baseline")
        history = {
            f["id"]: [v["input"] for v in f["history"]]
            for f in families
            if f["split"] == "verification"
        }
        return confirm(evidence["pairs"], history, policy["latency"])
    if 4 <= len(args) <= 8 and args[0] == "validate":
        sys.path.insert(0, str(Path(__file__).parent))
        from experiment_review import validate

        return validate(sys.modules[__name__], args)
    if len(args) == 3 and args[0] == "score":
        sys.path.insert(0, str(Path(__file__).parent))
        from experiment_family import score

        return score(sys.modules[__name__], Path(args[1]).resolve(), args[2])
    if len(args) in (6, 7) and args[0] == "grade":
        sys.path.insert(0, str(Path(__file__).parent))
        from experiment_review import review

        return review(sys.modules[__name__], args)
    if len(args) == 7 and args[0] == "trial":
        sys.path.insert(0, str(Path(__file__).parent))
        import experiment_trial

        return experiment_trial.run(sys.modules[__name__], args)
    if len(args) == 3 and args[0] == "graph-check":
        sys.path.insert(0, str(Path(__file__).parent))
        from experiment_graph_check import check

        return check(sys.modules[__name__], Path(args[1]), Path(args[2]).resolve())
    if len(args) in (1, 2) and args[0] == "register":
        sys.path.insert(0, str(Path(__file__).parent))
        from experiment_campaign import register

        return register(sys.modules[__name__], Path(args[1]) if len(args) == 2 else None)
    if len(args) in (2, 3, 4, 5) and args[0] in (
        "prepare",
        "screen",
        "optimize",
        "teach",
        "refine",
        "diagram",
        "investigate",
        "results",
        "replay",
        "review",
    ):
        sys.path.insert(0, str(Path(__file__).parent))
        import experiment_live

        return experiment_live.run(sys.modules[__name__], args)
    if len(args) == 4 and args[0] == "dashboard" and args[3] == "--include-answers":
        return dashboard(Path(args[1]), Path(args[2]), include_answers=True)
    if len(args) in (2, 3) and args[0] == "dashboard":
        return dashboard(Path(args[1]), Path(args[2]) if len(args) == 3 else None)
    if len(args) in (1, 2) and args[0] == "regression":
        sys.path.insert(0, str(Path(__file__).parent))
        from experiment_checks import regression

        dataset = load(ROOT / "docs/plans/rca-reader/experiments/python-v1.json")
        return regression(dataset, load(Path(args[1])) if len(args) == 2 else None)
    if len(args) == 2 and args[0] == "decision-check":
        return decision_check(Path(args[1]))
    if len(args) == 2 and args[0] == "rollback":
        from libraries.evaluation.python.decision import Decisions
        from libraries.evaluation.python.ledger import Ledger

        path = Path(args[1])
        require((path / "study.sqlite").is_file(), "missing study")
        return dict(active=Decisions(Ledger(path), {}).rollback(), live=0)
    if args == ["history"]:
        return historical_report()
    if len(args) == 2 and args[0] == "budget-check":
        return budget_check(Path(args[1]))
    if len(args) == 4 and args[0] == "reuse":
        return reuse_check(Path(args[1]), Path(args[2]), Path(args[3]))
    if len(args) == 4 and args[0] == "timing":
        return timing(Path(args[1]), Path(args[2]), Path(args[3]))
    if len(args) == 4 and args[0] == "smoke":
        return smoke(Path(args[1]), Path(args[2]), Path(args[3]))
    require(len(args) in (1, 2) and args[0] == "plan", "expected plan [file.json]")
    return manifest(Path(args[1]) if len(args) == 2 else REGISTRY / "screen.json")


if __name__ == "__main__":
    try:
        print(encode(dict(ok=True, **main(sys.argv[1:]))))
    except (
        ValueError,
        KeyError,
        TypeError,
        OSError,
        subprocess.SubprocessError,
    ) as error:
        print(
            encode(
                dict(
                    ok=False,
                    error=str(error),
                    next="Check the experiment definition and registry.",
                )
            )
        )
        sys.exit(1)
