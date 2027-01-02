"""Frozen Reader decision window. Registration reads local evidence only."""

from base64 import b64decode
from collections import Counter
from hashlib import sha256
from pathlib import Path
from types import ModuleType

from libraries.evaluation.python.plan import digest, require, resolve

CATEGORIES = {"algorithm", "implementation", "tests", "design"}
RESERVE = {"codex": 40, "claude": 40}
CHECKPOINTS = [10, 20, 30, 45, 60, 90]


def validate(api: ModuleType, rows: list, inputs: Path | None) -> int:
    base = api.ROOT / "docs/plans/rca-reader"
    old = (
        api.load(base / "captures/pilot.json")["cases"]
        + api.load(base / "captures/expanded/cases.json")
        + api.load(base / "experiments/python-v1.json")["cases"]
    )
    sources = {r["url"].rstrip("/") for r in old if "url" in r}
    ids = {r["id"] for r in old}
    subjects, images, texts = set(), set(), set()
    for r in rows:
        key = r["id"]
        url = r["provenance"].rstrip("/")
        require(key not in ids and url not in sources, "previous or duplicate task")
        require(r["semanticFamily"] not in subjects, "duplicate task semantics")
        subjects.add(r["semanticFamily"])
        ids.add(key)
        sources.add(url)
        sealed = r["split"] == "verification"
        require(
            r["history"] and r["difficulty"] and r["category"] in CATEGORIES,
            "incomplete family",
        )
        if sealed:
            require(
                r["commitment"] and "screens" not in r and "checks" not in r,
                "unsealed verification",
            )
            if inputs:
                private = api.load(inputs / (key + ".sealed"))
                require(
                    digest(private) == r["commitment"]
                    and all(private[k] == v for k, v in r.items() if k != "commitment"),
                    "verification changed",
                )
        else:
            require(r["expected"] and r["checks"], "missing checks")
        for i, step in enumerate(r["history"], 1):
            require(
                step["step"] == i
                and step["image"] not in images
                and step["text"] not in texts,
                "repeated or misordered input",
            )
            images.add(step["image"])
            texts.add(step["text"])
            if inputs:
                cap = api.load(inputs / f"{key}-{i}.json")
                require(digest(cap) == step["input"], "capture changed")
                require(
                    cap["mode"] == ("new" if i == 1 else "continue"),
                    "wrong capture order",
                )
                src = cap["sources"][0]
                require(
                    src["desktop"]["ax"]["blocks"]
                    and digest(src["desktop"]["ax"]["blocks"]) == step["text"]
                    and src["image"].startswith("data:image/png;base64,")
                    and sha256(
                        b64decode(src["image"].split(",", 1)[1], validate=True)
                    ).hexdigest()
                    == step["image"],
                    "need hybrid",
                )
    for group in ("architecture", "tuning"):
        counts = Counter(r["category"] for r in rows if r["split"] == group)
        require(counts == Counter(CATEGORIES), "missing or repeated category")
    require(
        len(rows) == 10 and sum(r["split"] == "verification" for r in rows) == 2,
        "holdout required",
    )
    return len(old)


def candidate(api: ModuleType, rows: list, assignment: list) -> dict:
    graphs = api.load(api.REGISTRY / "pipelines.json")
    stages = graphs["parallel" if len(assignment) == 2 else "combined"]
    require(len(stages) == len(assignment), "invalid assignment")
    for stage, (model, effort) in zip(stages, assignment, strict=True):
        if len(assignment) == 2:
            stage["prompt"] = stage["id"] + "@1.0.1"
        stage.update(model=model, parameters=dict(effort=effort))
    cases = {r["id"]: r["category"] for r in rows if r["split"] == "architecture"}
    model, effort = assignment[0]
    spec = dict(
        version=1,
        experiment="reader-decision",
        pipeline=stages,
        cases=list(cases),
        models=[
            dict(
                model=model,
                reasoning=[effort],
                inputs=["hybrid"],
                repetitions=1,
                checkpoints=CHECKPOINTS,
            )
        ],
        reserve=RESERVE,
        budget=60,
    )
    return resolve(spec, graphs, api.registry(), api.MODELS, cases)["candidates"][0]


def register(api: ModuleType, inputs: Path | None) -> dict:
    base = api.ROOT / "docs/plans/rca-reader/benchmarks"
    rows = api.load(base / "families.json")
    previous = validate(api, rows, inputs)
    policy = api.load(base / "window.json")
    candidates = {k: candidate(api, rows, v) for k, v in policy["assignments"].items()}
    steps = Counter()
    for row in rows:
        steps[row["split"]] += len(row["history"])
    stages = [stage for v in candidates.values() for stage in v["stages"]]
    arch = steps["architecture"] * len(stages)
    reserved = policy["verification"]["incumbentAttempts"] + steps["verification"] * (
        max(len(c["stages"]) for c in candidates.values()) + 1
    )
    require(
        arch == 20
        and reserved == 19
        and arch + reserved + policy["tuning"] + policy["reviews"] == 60,
        "window exceeds allowance",
    )
    estimates = {}
    for sub in RESERVE:
        models = [api.MODELS[s["model"]] for s in stages if s["subscription"] == sub]
        n = steps["architecture"]
        estimates[sub] = dict(
            calls=len(models) * n,
            seconds=n * sum(m["ms"] for m in models) / 1000,
            tokens=n * sum(m["tokens"] for m in models),
        )
    ui = api.ROOT / "frontend/mla-tamagui/features/reader"
    renderer = {
        str(f.relative_to(ui)): f.read_text()
        for f in sorted(ui.rglob("*.ts*"))
        if f.is_file() and "__tests__" not in f.parts
    }
    require(renderer, "missing Reader renderer")
    plan = dict(
        families=rows,
        candidates=candidates,
        policy=policy,
        previousFamilies=previous,
        calls=dict(
            architecture=arch,
            reserved=reserved,
            tuning=policy["tuning"],
            reviews=policy["reviews"],
        ),
        architectureEstimate=estimates,
        renderer=digest(renderer),
        rubrics={
            k: digest((api.REGISTRY / (k + "-v1.txt")).read_text())
            for k in ("visual", "algorithm-visual")
        },
        reserve=RESERVE,
        checks=digest(
            [rows, Path(__file__).with_name("experiment_checks.py").read_text()]
        ),
    )
    return dict(
        plan,
        digest=digest(plan),
        live=0,
        validatedInputs=sum(steps.values()) if inputs else 0,
    )
