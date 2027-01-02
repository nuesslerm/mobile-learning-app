"""Family-specific assertions for the registered Reader decision."""

from pathlib import Path
from types import ModuleType

from experiment_checks import execute, verify
from libraries.evaluation.python.plan import digest, encode, require

CSV = """def encode(value):
  special = {",", '"', "\\n", "\\r"}
  if any(ch in special for ch in value):
    return '"' + value.replace('"', '""') + '"'
  return value
"""
CALENDAR = """from datetime import timedelta
def advance(day, count):
  while count > 0:
    day += timedelta(days=1)
    if day.weekday() < 5:
      count -= 1
  return day
"""


def implementations(family: str) -> tuple[str, list[str]]:
    if family == "quote":
        return CSV, [
            CSV.replace("return value", """return '"' + value + '"'"""),
            CSV.replace('",", ', ""),
            CSV.replace("value.replace('\"', '\"\"')", "value"),
            CSV.replace('"\\n", ', ""),
            CSV.replace("return value", """return value or '""'"""),
            CSV.replace(', "\\r"', ""),
        ]
    require(family == "weekday", "no test evaluator")
    return CALENDAR, [
        CALENDAR.replace("while count", "if count == 0: count = 1\n  while count"),
        CALENDAR.replace("< 5", "< 6"),
        CALENDAR.replace(
            "while count",
            "if day.weekday()==5 and count: return day+timedelta(days=count)\n  while count",
        ),
        CALENDAR.replace(
            "while count",
            "if day.weekday()==6 and count: return day+timedelta(days=count+1)\n  while count",
        ),
        CALENDAR.replace("day +=", "previous = day\n    day +=").replace(
            "if day.weekday()",
            "if day.month != previous.month: return previous\n    if day.weekday()",
        ),
        CALENDAR.replace("while count", "skipped = False\n  while count").replace(
            "if day.weekday() < 5:\n      count -= 1",
            "if day.weekday() < 5 or skipped:\n      count -= 1\n    elif day.weekday() == 6:\n      skipped = True",
        ),
    ]


def assess(case: dict, step: int, code: str) -> dict:
    name = case["id"]
    checks = case["checks"]
    if name == "seal-a":
        checks = [pair for group in checks[:step] for pair in group]
    if case["category"] == "tests":
        reference, mutants = implementations(name)

        def run(fn: str) -> str:
            return execute(
                code
                + "\n"
                + fn
                + """
try:
  check("""
                + ("encode" if name == "quote" else "advance")
                + """)
except AssertionError:
  print("reject")
else:
  print("pass")
"""
            )

        return {"reference": run(reference) == "pass"} | {
            label: run(fn) == "reject"
            for label, fn in zip(checks, mutants, strict=True)
        }
    if case["category"] == "design":
        return {key: None for group in checks[:step] for key in group}
    if name in ("wheel", "factory"):
        return {data: execute(code, data) == expected for data, expected in checks}
    return {
        expr: execute(code + "\nprint(repr(" + expr + "))") == repr(expected)
        for expr, expected in checks
    }


def score(api: ModuleType, root: Path, key: str) -> dict:
    require(len(key) == 64 and key.isalnum(), "unknown trial")
    trial = api.load(root / "trials" / (key + ".json"))
    cases = api.load(api.ROOT / "docs/plans/rca-reader/benchmarks/families.json")
    family = next(c for c in cases if c["id"] == trial["spec"]["case"])
    require(
        trial["id"] == key
        and not trial["recorded"]
        and trial["history"]
        == [s["input"] for s in family["history"][: len(trial["history"])]],
        "unregistered submission",
    )
    if family["split"] == "verification":
        private = api.load(root / "sealed" / (family["id"] + ".json"))
        require(
            trial["spec"]["phase"] == "verification"
            and digest(private) == family["commitment"],
            "verification changed",
        )
        family = private
    verify()
    checks = assess(family, len(trial["history"]), trial["checked"]["code"] or "")
    data = dict(
        id=key,
        output=digest(trial["checked"]),
        category=family["category"],
        checks=checks,
    )
    folder = root / "scores"
    folder.mkdir(mode=0o700, exist_ok=True)
    file = folder / (key + ".json")
    if file.exists():
        require(api.load(file) == data, "score changed")
    else:
        with file.open("x") as f:
            f.write(encode(data))
    return dict(data, live=0)


def attach(api: ModuleType, root: Path, trial: dict, row: dict, private: bool) -> None:
    key = trial["id"]
    path = root / "scores" / (key + ".json")
    if not path.exists():
        return
    score = api.load(path)
    require(
        score["output"] == digest(trial["checked"]) and score["id"] == key,
        "unmatched score",
    )
    checks = score["checks"]
    evidence = root / "assessments" / (key + ".json")
    if evidence.exists():
        review = api.load(evidence)
        require(
            review["output"] == score["output"] and review["reason"],
            "unmatched assessment",
        )
        for label, value in review.get("requirements", {}).items():
            require(
                label in checks and checks[label] is None and type(value) is bool,
                "invalid requirement",
            )
            checks[label] = value
        if private:
            row["codeReason"] = review["reason"]
    require(
        checks and all(v is None or type(v) is bool for v in checks.values()),
        "invalid checks",
    )
    row["category"] = score["category"]
    row["checks"] = list(checks.values())
    failed = [k for k, v in checks.items() if v is False]
    if private and failed:
        row.setdefault("codeReason", "Failed checks · " + ", ".join(failed))
    row["card"]["correctness"] = (
        False
        if failed
        else None
        if None in checks.values()
        else all(checks.values()) and row["card"]["structure"]
    )
