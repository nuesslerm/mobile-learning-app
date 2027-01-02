"""Pure plan resolution. A candidate has one fixed model and effort per stage."""

from hashlib import sha256
from itertools import product
import json
import re

VERSION = "1.0.0"


def encode(value: object) -> str:
    return json.dumps(value, separators=(",", ":"), sort_keys=True, allow_nan=False)


def digest(value: object) -> str:
    return sha256(encode(value).encode()).hexdigest()


def require(condition: object, message: str) -> None:
    if not condition:
        raise ValueError(message)


def options(items: list, allowed: list | set | dict, label: str) -> list:
    require(
        isinstance(items, list)
        and items
        and len(set(items)) == len(items)
        and all(i in allowed for i in items),
        "invalid " + label,
    )
    return items


def ordered(stages: list, prompts: dict) -> list:
    pending = {}
    for stage in stages:
        key = stage["id"]
        require(
            re.fullmatch("[a-z][a-z0-9_-]*", key) and key not in pending,
            "invalid or duplicate stage",
        )
        require(stage["prompt"] in prompts, "unknown prompt")
        require(
            set(stage)
            <= {
                "id",
                "prompt",
                "model",
                "parameters",
                "inputs",
                "depends",
                "evaluators",
                "when",
            },
            "unknown stage option",
        )
        require(set(stage["parameters"]) == {"effort"}, "unsupported parameters")
        options(
            stage["evaluators"],
            {"structure@1", "python@1", "consistency@1"},
            "evaluator",
        )
        require(
            isinstance(stage["depends"], list)
            and len(set(stage["depends"])) == len(stage["depends"]),
            "invalid dependencies",
        )
        options(stage["inputs"], {"$capture", *stage["depends"]}, "input reference")
        if "when" in stage:
            cond = stage["when"]
            require(
                set(cond) == {"stage", "result"}
                and cond["stage"] in stage["depends"]
                and cond["result"] in ("pass", "fail"),
                "invalid condition",
            )
        pending[key] = stage
    require(pending, "empty graph")
    resolved = {}
    while pending:
        ready = [
            key for key, s in pending.items() if set(s["depends"]) <= resolved.keys()
        ]
        require(ready, "cycle or missing dependency")
        for key in ready:
            resolved[key] = pending.pop(key)
    return list(resolved.values())


def resolve(spec: dict, graphs: dict, prompts: dict, models: dict, cases: dict) -> dict:
    require(
        spec["version"] == 1 and re.fullmatch("[a-z0-9-]+", spec["experiment"]),
        "invalid experiment",
    )
    require(
        set(spec)
        == {
            "version",
            "experiment",
            "pipeline",
            "cases",
            "models",
            "reserve",
            "budget",
        },
        "unknown option",
    )
    require(
        type(spec["budget"]) is int and spec["budget"] > 0,
        "positive invocation budget required",
    )
    require(
        set(spec["reserve"]) == {"claude", "codex"}
        and all(type(x) is int and 0 <= x <= 100 for x in spec["reserve"].values()),
        "invalid reserve",
    )
    selected = options(spec["cases"], cases, "case")
    graph = spec["pipeline"]
    stages = ordered(graphs[graph] if isinstance(graph, str) else graph, prompts)
    candidates, totals = [], {}
    for entry in spec["models"]:
        require(
            set(entry)
            == {"model", "reasoning", "inputs", "repetitions", "checkpoints"},
            "invalid model settings",
        )
        name, n, times = entry["model"], entry["repetitions"], entry["checkpoints"]
        require(name in models, "unsupported model")
        require(type(n) is int and 1 <= n <= 100, "invalid repetitions")
        require(
            times
            and all(type(x) is int and x > 0 for x in times)
            and sorted(set(times)) == times,
            "invalid checkpoints",
        )
        modes = options(entry["reasoning"], models[name]["efforts"], "reasoning")
        variants = options(
            entry["inputs"], {"ax", "screenshot", "hybrid"}, "input variant"
        )
        for effort, variant in product(modes, variants):
            pipeline = []
            for stage in stages:
                m = name if stage["model"] == "$candidate" else stage["model"]
                e = stage["parameters"]["effort"]
                e = effort if e == "$effort" else e
                require(
                    m in models and e in models[m]["efforts"],
                    "unsupported stage model or effort",
                )
                info = models[m]
                subscription = info["subscription"]
                workload = totals.setdefault(
                    subscription, dict(calls=0, tokens=0, seconds=0)
                )
                calls = len(selected) * n
                workload["calls"] += calls
                workload["tokens"] += info["tokens"] * calls
                workload["seconds"] += info["ms"] * calls / 1000
                pipeline.append(
                    dict(
                        stage,
                        model=m,
                        subscription=subscription,
                        parameters={"effort": e},
                        revision=prompts[stage["prompt"]]["digest"],
                    )
                )
            candidate = dict(
                model=name, effort=effort, variant=variant, stages=pipeline
            )
            candidates.append(
                dict(candidate, id=digest(candidate), repetitions=n, checkpoints=times)
            )
    require(
        candidates and len({c["id"] for c in candidates}) == len(candidates),
        "missing or duplicate candidate",
    )
    for row in totals.values():
        row["seconds"] = round(row["seconds"], 3)
    return dict(
        version=VERSION,
        contract="1.1.0",
        experiment=spec["experiment"],
        definition=digest(spec),
        cases=selected,
        candidates=candidates,
        reserve=spec["reserve"],
        budget=spec["budget"],
        estimate=dict(
            subscriptions=totals,
            maximumCalls=sum(r["calls"] for r in totals.values()),
            parallelSubscriptionSeconds=max(r["seconds"] for r in totals.values()),
            basis="Historical text only. Sol uses Astra. Tokens are not subscription charges.",
        ),
    )
