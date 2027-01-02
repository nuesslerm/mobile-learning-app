"""Small-sample summaries for independent Reader submissions and revisions."""

from math import ceil, sqrt
from statistics import median


def distribution(sample: list) -> dict:
    xs = sorted(v for v in sample if v is not None)
    if not xs:
        return dict(n=0, median=None, p95=None)
    return dict(n=len(xs), median=median(xs), p95=xs[ceil(0.95 * len(xs)) - 1])


def rate(sample: list) -> dict:
    n = len(sample)
    count = sum(x is True for x in sample)
    missing = sum(x is None for x in sample)
    if n == 0:
        return dict(passed=0, n=0, unknown=0, interval=None)
    z = 1.96
    mean = count / n
    scale = 1 + z * z / n
    center = (mean + z * z / (2 * n)) / scale
    margin = z * sqrt(mean * (1 - mean) / n + z * z / (4 * n * n)) / scale
    return dict(
        passed=count,
        n=n,
        unknown=missing,
        interval=[round(max(0, center - margin), 3), round(min(1, center + margin), 3)],
    )


def summarize(rows: list) -> list:
    groups = {}
    for row in rows:
        if not row.get("reused"):
            key = (
                row["model"],
                row["effort"],
                row["prompt"],
                row["pipeline"],
                row["variant"],
                row["card"]["step"],
                row["phase"],
            )
            groups.setdefault(key, []).append(row)
    summaries = []
    for (
        model,
        effort,
        prompt,
        pipeline,
        variant,
        step,
        phase,
    ), group in groups.items():
        durations = [r["card"]["completionMs"] for r in group]
        scores = {
            field: rate([r["card"].get(field) for r in group])
            for field in ("correctness", "generated", "structure", "beginner")
        }
        tokens = [r["tokens"] for r in group if r["tokens"] is not None]
        summaries.append(
            dict(
                model=model,
                effort=effort,
                prompt=prompt,
                pipeline=pipeline,
                variant=variant,
                step=step,
                phase=phase,
                distinctCases=len({r["task"] for r in group}),
                observations=len(group),
                scores=scores,
                completion=distribution(durations),
                first=distribution([r["first"] for r in group]),
                codeAvailable=distribution([r["codeAvailableMs"] for r in group]),
                tokens=sum(tokens) if tokens else None,
                measured=len(tokens),
                completedBy={
                    str(t): sum(ms is not None and ms <= t * 1000 for ms in durations)
                    for t in (10, 20, 30, 45, 60, 90)
                },
            )
        )
    return summaries
