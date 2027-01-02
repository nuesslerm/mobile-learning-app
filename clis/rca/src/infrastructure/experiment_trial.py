"""One Reader submission. Each stage has its own receipt and native section stream."""

from collections.abc import Callable
from pathlib import Path
from types import ModuleType
import hashlib
import json
import os
import subprocess
import threading
import time

from libraries.evaluation.python.execute import execute
from libraries.evaluation.python.ledger import Ledger, fingerprint
from libraries.evaluation.python.plan import digest, encode, require
from experiment_campaign import CHECKPOINTS, RESERVE

SECTIONS = (
    "Question",
    "Answer",
    "Code",
    "Sources",
    "Cost",
    "Example",
    "Takeaway",
    "Walkthrough",
)
SPLIT = {
    "solution": {"Question", "Code", "Sources", "Walkthrough"},
    "explanation": {"Answer", "Example", "Takeaway", "Cost"},
}


class Stream:
    def __init__(self, path: Path, observe: Callable | None = None) -> None:
        self.path = path
        self.observe = observe
        self.lock = threading.Lock()
        self.parts = {}
        self.useful = {}
        self.first = {}
        self.started = time.monotonic_ns()

    def ms(self) -> int:
        return (time.monotonic_ns() - self.started) // 1_000_000

    def record(self, name: str, event: dict) -> None:
        if self.observe:
            self.observe(name, event, self, "before")
        with self.lock:
            now = self.ms()
            if event["event"] == "delta" and event["text"]:
                self.first.setdefault(name, now)
            if event["event"] != "parsed":
                return
            allowed = SPLIT.get(name, SECTIONS if name == "answer" else ())
            with self.path.open("a") as out:
                for edit in event["sections"]:
                    part = edit["part"]
                    if part not in allowed:
                        continue
                    data = self.parts.get(part, "").encode()
                    require(edit["offset"] <= len(data), "out of order Reader edit")
                    value = data[: edit["offset"]].decode() + edit["text"]
                    self.parts[part] = value
                    out.write(encode(dict(ms=now, stage=name, **edit)) + "\n")
                    if part == "Answer" and value.strip().strip("#"):
                        self.useful.setdefault("explanation", now)
                if "Sources" in allowed and event.get("sources") is not None:
                    self.parts["Sources"] = event["sources"]
                if "Code" in allowed and event["code"]:
                    self.useful.setdefault("code", now)
        if self.observe:
            self.observe(name, event, self, "after")

    def text(self) -> str:
        with self.lock:
            return "\n\n".join(
                f"## {k}\n{self.parts[k].strip()}"
                for k in SECTIONS
                if self.parts.get(k, "").strip()
            )


def perform(
    api: ModuleType,
    binary: Path,
    ledger: Ledger,
    spec: dict,
    capture: dict,
    history: list,
    *,
    fixture: dict | None = None,
    observe: Callable | None = None,
    prior: str | None = None,
    windows: Callable | None = None,
    queues: dict | None = None,
) -> dict:
    """Run the same graph with either recorded provider events or admitted native turns."""
    home = ledger.path
    stages = spec["stages"]
    replay = fixture is not None
    require(replay or windows is not None, "missing quota check")
    require(
        bool(stages) and len({s["id"] for s in stages}) == len(stages), "invalid graph"
    )
    require(
        len(
            {
                s["id"]
                for s in stages
                if s["id"] in {"answer", "solution", "explanation"}
            }
        )
        in (1, 2),
        "missing generation",
    )
    token = digest([spec, history, prior])
    file = home / (token + ".stream")
    if file.exists():
        require(
            not (home / "trials" / (token + ".json")).exists(),
            "submission already recorded",
        )
        file.rename(home / (token + "." + str(time.time_ns()) + ".interrupted"))
    stream = Stream(file, observe)
    locks = queues or {s["subscription"]: threading.Lock() for s in stages}
    prompts = api.registry()
    started = time.time_ns()
    slots = {}

    def dispatch(stage: dict, parents: dict) -> dict:
        name = stage["id"]
        sub = stage["subscription"]
        queued = stream.ms()
        if observe:
            observe(name, {"event": "queued"}, stream, "before")
        with locks[sub]:
            runtime = dict(
                host=spec["host"],
                backend="recorded" if replay else "native",
                prior=digest(prior),
            )
            if fixture is not None:
                runtime["fixture"] = digest(fixture[name])
            key = fingerprint(
                stage, history, parents, spec.get("repetition", 1), runtime
            )
            require(
                prompts[stage["prompt"]]["digest"] == stage["revision"],
                "stage prompt changed",
            )
            limits = windows(sub) if windows is not None else []
            meta = dict(
                trial=token,
                case=spec["case"],
                history=history,
                assignment=spec["label"],
                step=len(history),
            )
            admission = ledger.admit(
                spec["phase"],
                key,
                stage,
                spec["cap"],
                RESERVE,
                limits,
                api.MODELS[stage["model"]]["tokens"],
                meta,
            )
            slots[name] = dict(
                queuedMs=queued,
                dispatchMs=stream.ms(),
                attempt=1,
                admission=admission["status"],
            )
            if admission.get("reused"):
                saved = api.load(home / (key + ".json"))
                for line in (
                    (home / (saved["receipt"] + ".jsonl")).read_text().splitlines()
                ):
                    event = json.loads(line)
                    if event["event"] == "parsed":
                        stream.record(name, event)
                return admission
            if admission["status"] != "admitted":
                return admission
            call = dict(
                model=stage["model"],
                effort=stage["parameters"]["effort"],
                fast=stage["parameters"].get("fast"),
                replay=str(home),
                template=prompts[stage["prompt"]]["template"],
                checkpoints=CHECKPOINTS,
                upstream=encode({k: v["text"] for k, v in parents.items()})
                if parents
                else "",
            )
            if fixture is not None:
                call.update(
                    recorded=fixture[name]["chunks"],
                    failure=fixture[name].get("failure", False),
                )
            else:
                call.update(recorded=[], admission=key)
            result: dict
            try:
                result = api.invoke(
                    binary,
                    dict(stage=call, capture=capture, prior=prior, end_to_end=False),
                    home,
                    lambda event: stream.record(name, event),
                )
                if result["status"] == "complete":
                    if name in SPLIT:
                        result["verdict"] = (
                            "fail" if set(result["missing"]) & SPLIT[name] else "pass"
                        )
                    elif name == "consistency":
                        result["verdict"] = (
                            "pass"
                            if result["text"].strip().split()[:1] == ["PASS"]
                            else "fail"
                        )
            except (
                OSError,
                ValueError,
                TypeError,
                KeyError,
                subprocess.SubprocessError,
            ) as err:
                result = dict(
                    status="failed", verdict="error", error=type(err).__name__
                )
            result.update(loadEnd=os.getloadavg()[0])
            return ledger.finish(key, result)

    def run(stage: dict, parents: dict) -> dict:
        row = dispatch(stage, parents)
        slots[stage["id"]]["finishedMs"] = stream.ms()
        return row

    rows = execute(stages, run)
    duration = stream.ms()
    raw = stream.text()
    checked = json.loads(
        subprocess.check_output([binary, "inspect"], input=raw.encode())
    )
    observations = []
    for stage in stages:
        name = stage["id"]
        result = rows[name]
        slot = slots.get(name, {})
        reused = bool(result.get("reused"))
        active = slot.get("admission") == "admitted"
        observations.append(
            dict(
                stage,
                id=name,
                receipt=result.get("receipt"),
                key=result.get("key"),
                state=result["status"],
                reused=reused,
                queueMs=slot["dispatchMs"] - slot["queuedMs"] if active else None,
                startMs=slot.get("dispatchMs") if active else None,
                endMs=slot.get("finishedMs") if active else None,
                firstMs=stream.first.get(name),
                attempts=int(active),
                retries=0,
                tokens=result.get("tokens"),
                cost=result.get("reportedCost"),
                providerTurns=result.get("providerTurns"),
                rerouted="rerouted" in result.get("events", []),
                observed=result.get("identities", []),
                verdict=result.get("verdict"),
            )
        )
    reused = any(s["reused"] for s in observations)
    trial = dict(
        id=token,
        startedNs=started,
        stages=observations,
        first=min(stream.first.values(), default=None),
        codeAvailableMs=stream.useful.get("code") if not reused else None,
        explanationAvailableMs=stream.useful.get("explanation") if not reused else None,
        completionMs=duration if not reused else None,
        history=history,
        reused=reused,
        recorded=replay,
        spec=spec,
        checked=checked,
        raw=raw,
        live=sum(s["attempts"] for s in observations) if not replay else 0,
    )
    return trial


def delivered(trial: dict) -> bool:
    if "delivered" in trial:
        return trial["delivered"] == "complete"
    return all(s["state"] in ("complete", "skipped") for s in trial["stages"])


def spans(trial: dict) -> list:
    items = []
    for stage in trial["stages"]:
        if stage["startMs"] is None:
            continue
        label = stage["id"] + " · " + stage["model"]
        start = stage["startMs"]
        detail = f"{stage['prompt']} · {stage['parameters']['effort']} · queue {stage['queueMs']} ms · {stage['attempts']} attempt · {stage['state']}"
        items.append(
            dict(
                name=label,
                kind="model",
                requestId=stage["receipt"],
                startMs=start,
                endMs=stage["endMs"],
                failed=stage["state"] != "complete",
                detail=detail,
            )
        )
        if stage["firstMs"] is not None:
            items.append(
                dict(
                    name=stage["id"] + " · First provider text",
                    kind="token",
                    startMs=stage["firstMs"],
                    endMs=stage["firstMs"],
                    detail="Text arrived at the provider adapter.",
                )
            )
    for name, key in [
        ("Code parsed", "codeAvailableMs"),
        ("Explanation parsed", "explanationAvailableMs"),
    ]:
        t = trial[key]
        if t is not None:
            items.append(
                dict(
                    name=name,
                    kind="stream",
                    startMs=t,
                    endMs=t,
                    detail="Parsed by RCA. Screen paint is measured separately.",
                )
            )
    if trial["completionMs"] is not None and delivered(trial):
        items.append(
            dict(
                name="Answer delivered" if "delivered" in trial else "Stages complete",
                kind="completion",
                startMs=trial["completionMs"],
                endMs=trial["completionMs"],
                detail="Selected answer complete. Background work can finish later."
                if "delivered" in trial
                else "All required stages finished. Reader display is measured separately.",
            )
        )
    return sorted(items, key=lambda item: item["startMs"])


def export(row: dict, private: bool) -> dict:
    from experiment_live import answer_sections

    spec = row["spec"]
    stages = row["stages"]
    checked = row["checked"]
    receipt = row.get("answerReceipt") or next(
        (s["receipt"] for s in stages if s["receipt"] and not s["reused"]), None
    )
    ok = delivered(row)
    code = checked.get("code") or ""
    work = [s for s in stages if s["attempts"]]
    promptHash = digest([s["revision"] for s in stages])
    effort = " + ".join(dict.fromkeys(s["parameters"]["effort"] for s in stages))
    completion = row["completionMs"] if ok else None
    card = dict(
        step=len(row["history"]),
        correctness=None,
        structure=ok and not checked["missing"],
        generated=ok,
        completionMs=completion,
        completedIn30=completion <= 30000 if completion is not None else None,
        beginner=None,
        consistency=None,
        eligible=False,
    )
    card.update(row.get("score", {}))
    result = dict(
        id=row["id"],
        phase=spec["phase"],
        benchmark=spec["benchmark"],
        task=spec["case"],
        proposal=spec["label"],
        candidate=spec["label"],
        reused=row["reused"],
        recorded=row["recorded"],
        startedNs=row["startedNs"],
        outputHash=digest(checked["text"]),
        model=" + ".join(dict.fromkeys(s["model"] for s in stages)),
        actual=list(dict.fromkeys(m for s in stages for m in s["observed"])) or None,
        effort=effort,
        prompt=" + ".join(s["prompt"] for s in stages),
        promptHash=promptHash,
        pipeline=spec["pipeline"],
        stages=stages,
        spans=spans(row),
        variant="hybrid",
        tokens=sum(s["tokens"] for s in work)
        if work and all(s["tokens"] is not None for s in work)
        else None,
        first=row["first"],
        codeAvailableMs=row["codeAvailableMs"],
        explanationAvailableMs=row["explanationAvailableMs"],
        match=digest(row["history"]),
        inputHash=digest(row["history"]),
        history=row["history"],
        state="complete" if ok else "failed",
        receipt=receipt,
        revision=spec["host"],
        parent=spec.get("parent"),
        missing=checked["missing"],
        card=card,
    )
    if private:
        result.update(
            answer=answer_sections(checked["text"], code), review=row.get("review")
        )
    return result


def save(root: Path, trial: dict) -> None:
    folder = root / "trials"
    folder.mkdir(exist_ok=True, mode=0o700)
    path = folder / (trial["id"] + ".json")
    with path.open("x") as out:
        out.write(encode(trial))


def progress(root: Path, row: dict) -> list:
    if row["reused"] or row["recorded"]:
        return []
    path = root / (row["id"] + ".stream")
    if not path.is_file():
        return []
    with path.open() as stream:
        edits = [json.loads(line) for line in stream]
    end = row["card"]["completionMs"]
    return [
        dict(
            second=t,
            status="final" if end is not None and end <= t * 1000 else "pending",
            code=row["codeAvailableMs"] is not None
            and row["codeAvailableMs"] <= t * 1000,
            explanation=row["explanationAvailableMs"] is not None
            and row["explanationAvailableMs"] <= t * 1000,
            edits=sum(e["ms"] <= t * 1000 for e in edits),
        )
        for t in CHECKPOINTS
    ]


def results(api: ModuleType, root: Path, include_answers: bool) -> dict:
    from experiment_family import attach

    by_id = {}
    judgments = []
    for path in sorted((root / "trials").glob("*.json")):
        trial = api.load(path)
        row = export(trial, include_answers)
        row["thresholds"] = progress(root, row)
        attach(api, root, trial, row, include_answers)
        by_id[row["id"]] = row
    for path in sorted((root / "reviews").glob("*.json")):
        review = api.load(path)
        for key, verdict in zip(review["ids"], review["verdicts"], strict=True):
            row = by_id[key]
            require(row["card"]["beginner"] is None, "duplicate verdict")
            row["card"].update(
                beginner=verdict["pass"], consistency=verdict["agreement"]
            )
            judgments.append(
                dict(
                    verdict,
                    target=row["receipt"],
                    identity=review["judge"],
                    rerender=False,
                )
            )
    return dict(rows=list(by_id.values()), judgments=judgments, live=0)


def run(api: ModuleType, args: list) -> dict:
    from experiment_campaign import register
    from experiment_live import access, quota

    inputs, home = Path(args[1]).resolve(), Path(args[2]).resolve()
    label, case, step = args[3], args[4], int(args[5])
    plan = register(api, inputs)
    pins = api.load(api.ROOT / "docs/plans/rca-reader/benchmarks/stage-pins.json")
    require(pins["digest"] == plan["digest"], "registration changed")
    task = next((r for r in plan["families"] if r["id"] == case), None)
    repair = label in {"A2", "B2", "C2", "A3", "B3", "D"}
    if not task:
        raise ValueError("case outside architecture window")
    require(1 <= step <= len(task["history"]), "unknown submission")
    base = "C" if label == "D" else label[0] if repair else label
    stages = plan["candidates"][base]["stages"]
    if repair:
        versions = {"answer": "answer@1.4.0", "explanation": "explanation@1.0.2"}
        if label == "D":
            versions["explanation"] = "explanation@1.0.3"
            stages[1].update(inputs=["$capture", "solution"], depends=["solution"])
        elif label.endswith("3"):
            versions["answer"] = "answer@1.5.0"
        registry = api.registry()
        for s in stages:
            if s["id"] in versions:
                prompt = versions[s["id"]]
                s.update(prompt=prompt, revision=registry[prompt]["digest"])

    history = [h["input"] for h in task["history"][:step]]
    capture = api.load(inputs / (case + "-1.json"))
    prior = None
    spec = dict(
        host=plan["digest"],
        case=case,
        label=label,
        phase="architecture",
        cap=plan["calls"]["architecture"],
        pipeline="Combined" if len(stages) == 1 else "Parallel",
        stages=stages,
        benchmark=dict(
            id="reader-148-architecture",
            name="Generate code and explanation in parallel",
            revision=plan["digest"],
            hypothesis="Splitting the work shortens time to a usable answer without losing agreement.",
        ),
    )
    if task["split"] == "verification":
        path = api.ROOT / "docs/plans/rca-reader/benchmarks/finalist.json"
        frozen = path.read_bytes()
        pin = json.loads(frozen)
        require(
            hashlib.sha256(frozen).hexdigest()
            == "40dd0dd13c9910a16b7b39fea5babc924537b11c68e3c9ed9e6e42e1bed52e91"
            and pin["registration"] == plan["digest"]
            and pin["route"][task["category"]] == label
            and pin["candidates"][label]["stages"] == stages,
            "only the frozen finalist can run on verification cases",
        )
        spec.update(
            phase="verification",
            cap=plan["calls"]["reserved"],
            benchmark=dict(
                id="reader-148-verification",
                name="Compare the frozen finalist to the deployed Reader",
                revision=plan["digest"],
                hypothesis="A single combined answer improves two unseen problems without regressions.",
            ),
        )
        folder = home / "sealed"
        if args[6] == "live":
            folder.mkdir(mode=0o700, exist_ok=True)
            file = folder / (case + ".json")
            private = api.load(inputs / (case + ".sealed"))
            require(digest(private) == task["commitment"], "verification changed")
            if not file.exists():
                with file.open("x") as f:
                    f.write(encode(private))
            require(api.load(file) == private, "saved verification changed")
    if repair or task["split"] == "tuning":
        spec.update(
            phase="tuning",
            cap=plan["calls"]["tuning"],
            benchmark=dict(
                id="reader-148-teaching",
                name="Include the input and explain the choice",
                revision=api.registry()["answer@1.4.0"]["digest"],
                hypothesis="A beginner can check the example without looking up omitted constraints.",
            ),
        )
    if label == "D":
        spec.update(
            pipeline="Sequential",
            benchmark=dict(
                id="reader-148-sequential",
                name="Explain the actual implementation",
                revision=stages[1]["revision"],
                hypothesis="Seeing the solution prevents the explanation from inventing incompatible rules.",
            ),
        )
    elif label in {"A3", "B3"} or task["split"] == "tuning" and not repair:
        spec["benchmark"] = dict(
            id="reader-148-transfer",
            name="Keep one program and one worked example",
            revision=api.registry()["answer@1.5.0"]["digest"],
            hypothesis="Concrete transitions and one code block improve the explanation on new families.",
        )
    if step == 2:
        key = digest([spec, history[:1], None])
        parent = api.load(home / "trials" / (key + ".json"))
        require(
            parent["history"] == history[:1]
            and parent["spec"] == spec
            and not parent["recorded"],
            "missing matching original",
        )
        prior = parent["checked"]["text"]
        spec["parent"] = dict(answer=dict(key=key, outputHash=digest(prior)))
        capture["sources"].extend(api.load(inputs / (case + "-2.json"))["sources"])
    token = digest([spec, history, prior])
    if (home / "trials" / (token + ".json")).is_file():
        return dict(id=token, live=0, existing=True)
    require(args[6] in ("plan", "live"), "expected plan or live")
    if args[6] == "plan":
        return dict(
            id=token, live=0, settings=stages, history=history, maximumCalls=len(stages)
        )
    ledger = Ledger(home)
    binary = api.build()
    settings = access()
    for stage in stages:
        require(
            stage["parameters"]["effort"] in settings["models"].get(stage["model"], []),
            "unsupported provider settings",
        )
    load = os.getloadavg()[0]
    require(load < 10, "host load too high")

    def windows(sub: str) -> list:
        return [
            dict(w, projected=1)
            for w in quota(ledger, sub)
            if not w.get("reset") or w["reset"] > time.time()
        ]

    t = perform(
        api, binary, ledger, spec, capture, history, prior=prior, windows=windows
    )
    t.update(load=load, loadEnd=os.getloadavg()[0], versions=settings["versions"])
    save(home, t)
    return dict(
        id=t["id"],
        live=t["live"],
        stages=[
            dict(id=s["id"], state=s["state"], tokens=s["tokens"]) for s in t["stages"]
        ],
        missing=t["checked"]["missing"],
    )
