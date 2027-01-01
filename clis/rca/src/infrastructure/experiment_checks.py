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
