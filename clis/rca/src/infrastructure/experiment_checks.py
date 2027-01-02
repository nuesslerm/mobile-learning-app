"""Run generated Python in the local macOS sandbox with fixed reference vectors."""

import ast
import re
from pathlib import Path
import subprocess
import sys
import tempfile
from libraries.evaluation.python.plan import require


def execute(code: str, data: str = "") -> str:
    python = Path(sys.executable).resolve()
    limits = """import resource
resource.setrlimit(resource.RLIMIT_CPU,(1,1))
resource.setrlimit(resource.RLIMIT_FSIZE,(4096,4096))
"""
    with tempfile.TemporaryFile() as output:
        try:
            result = subprocess.run(
                [
                    "/usr/bin/sandbox-exec",
                    "-D",
                    "PYTHON=" + str(python),
                    "-D",
                    "RUNTIME=" + str(Path(sys.base_prefix).resolve()),
                    "-f",
                    str(Path(__file__).with_name("reader-sandbox.sb")),
                    str(python),
                    "-ISB",
                    "-c",
                    limits
                    + "exec(compile("
                    + repr(code)
                    + ",'<answer>','exec'),{'__name__':'__main__'})",
                ],
                input=data.encode(),
                stdout=output,
                stderr=subprocess.DEVNULL,
                timeout=3,
                env={"LANG": "en_US.UTF-8"},
                cwd="/",
            )
        except subprocess.TimeoutExpired:
            return "timeout"
        output.seek(0)
        return (
            output.read(4096).decode(errors="replace").strip()
            if result.returncode == 0
            else "error"
        )


def verify() -> None:
    require(execute("print(13)") == "13", "isolated interpreter unavailable")
    for probe in (
        "open(" + repr(str(Path(__file__).resolve())) + ")",
        "import socket; socket.create_connection(('127.0.0.1',8896))",
    ):
        require(
            execute("try:\n " + probe + "\nexcept PermissionError: print(13)") == "13",
            "missing sandbox restriction",
        )


def algorithms(case: str, code: str, vectors: list) -> tuple[list, bool | None]:
    try:
        tree = ast.parse(code)
    except SyntaxError:
        return [False], False
    method = {"oranges": "orangesRotting", "water": "trap"}.get(case)
    function = ""
    interface = None
    if method:
        interface = any(
            isinstance(t, ast.ClassDef)
            and t.name == "Solution"
            and any(isinstance(i, ast.FunctionDef) and i.name == method for i in t.body)
            for t in tree.body
        )
        function = (
            "Solution()." + method
            if interface
            else next(
                (
                    t.name
                    for t in tree.body
                    if isinstance(t, ast.FunctionDef) and not t.name.startswith("_")
                ),
                "",
            )
        )
        if not function:
            return [False], False
    checks = []
    for vector in vectors:
        if case == "flight":
            flights = vector["flights"]
            data = f"{vector['n']} {len(flights)}\n" + "".join(
                "%s %s %s\n" % tuple(r) for r in flights
            )
            actual = execute(code, data)
            expected = vector["price"]
        else:
            args, expected = (
                ([vector["grid"]], vector["minutes"]) if case == "oranges" else vector
            )
            actual = execute(code + "\nprint(" + function + "(*" + repr(args) + "))")
        checks.append(actual == str(expected))
    return checks, all(checks) if case == "flight" else interface


def worker_checks(text: str, step: int) -> list:
    """Only credit explicit, observable claims. Ambiguous prose needs review."""
    text = re.sub(r"(?m)^(from|import) .*?$", "", text.lower())
    claims = [r"\bmodule\b", r"\bimports?\b", r"\bname\b", r"\bclass\s+\w+"]
    if step == 2:
        claims.extend(
            [
                r"classic",
                r"same.origin",
                r"credentials",
                r"\b(options?|dictionary)\b",
                r"\b(legacy|string|overload)\b",
            ]
        )
    return [True if re.search(pattern, text) else None for pattern in claims]


def regression(dataset: dict, submissions: dict | None = None) -> dict:
    """Replay the holdout locally. Never include these cases in prompt feedback."""
    from libraries.evaluation.python.plan import digest

    verify()
    cases = dataset["cases"]
    ids = {c["id"] for c in cases}
    require(
        len(ids) == len(cases) and dataset["split"] == "held-out", "invalid holdout"
    )
    if submissions is not None:
        require(
            isinstance(submissions, dict)
            and set(submissions) == ids
            and all(isinstance(s, str) for s in submissions.values()),
            "expected one Python answer per held-out ID",
        )

    def grade(case: dict, answer: str) -> list:
        if case["kind"] != "test-writing":
            return [
                execute(answer + "\nprint(" + expr + ")") == repr(expected)
                for expr, expected in case["checks"]
            ]

        def probe(subject: str) -> str:
            return execute(
                subject
                + "\n"
                + answer
                + "\ntry:\n  check(fee)\nexcept AssertionError:\n  print('rejected')\nelse:\n  print('accepted')"
            )

        return [probe(case[k]) == "accepted" for k in ("subject", "equivalent")] + [
            probe(bug) == "rejected" for _, bug in mutations(case)
        ]

    def mutations(case: dict) -> list:
        body = case.get("subject", case["reference"])
        changes = []
        for reason, old, new in case["defects"]:
            require(body.count(old) == 1, "defect anchor changed")
            changed = body.replace(old, new)
            ast.parse(changed)
            changes.append((reason, changed))
        if "starter" in case:
            changes.append(("original bug", case["starter"]))
        return changes

    results = []
    for case in cases:
        key = case["id"]
        reference = case["reference"]
        checks = grade(case, reference)
        require(bool(checks) and all(checks), "invalid reference " + key)
        if case["kind"] == "test-writing":
            controls = [
                ("weak assertions", "def check(fee):\n  assert fee(1,False)==300"),
                ("unconditional failure", "def check(fee):\n  assert False"),
            ]
        else:
            controls = mutations(case)
        defects = [
            dict(name=label, detected=not all(grade(case, source)))
            for label, source in controls
        ]
        require(all(d["detected"] for d in defects), "missed regression " + key)
        assessment = (
            grade(case, submissions[key]) if submissions is not None else checks
        )
        results.append(
            dict(
                id=key,
                kind=case["kind"],
                reference=digest(reference),
                checks=assessment,
                passed=all(assessment),
                controls=defects,
            )
        )
    return dict(
        version=dataset["version"],
        dataset=digest(dataset),
        live=0,
        mode="reference" if submissions is None else "submission",
        passed=all(r["passed"] for r in results),
        cases=results,
    )
