"""Check Python annotations, types, and dependency direction for wf packages."""

import ast
from importlib.util import resolve_name
from collections import Counter
import json
from pathlib import Path
import subprocess
from typing import Any


RINGS = ("domain", "application", "infrastructure")
# `api` holds the commands of a package whose entry point would otherwise hold them all; it may use every ring.
LAYERS = (*RINGS, "api")
PACKAGE_ROOT_FILES = ("__init__.py", "__main__.py")
TEST_DIRS = ("tests", "testing")
DOMAIN_IO = frozenset({
    "asyncio", "builtins", "fcntl", "ftplib", "http", "io", "os", "pathlib", "shutil",
    "socket", "sqlite3", "subprocess", "sys", "tempfile", "time", "urllib.request",
})
DOMAIN_EFFECTS = frozenset({"input", "open", "print"})
RULES = "F,ANN001,ANN002,ANN003,ANN201,ANN202,ANN204,ANN205,ANN206"


def _output(root: Path, command: list[str], *, statuses: tuple[int, ...] = (0,)) -> str:
    try:
        result = subprocess.run(command, cwd=root, capture_output=True, text=True, timeout=120, check=False)
    except subprocess.TimeoutExpired as error:
        raise ValueError(f"{command[0]} check exceeded 120 seconds") from error
    if result.returncode not in statuses:
        raise ValueError(f"{command[0]} check failed: {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout


def _python_sources(root: Path) -> list[str]:
    return [
        file for file in _output(
            root, ["git", "ls-files", "-z", "--cached"],
        ).split("\0") if file.endswith(".py") and (root / file).is_file()
    ]


def _type_diagnostics(root: Path, files: list[str]) -> list[tuple[str, int, str]]:
    if not files:
        return []
    report = _output(root, [
        "uvx", "--from", "ty==0.0.4", "ty", "check", "--python-version", "3.11",
        "--extra-search-path", "clis", "--output-format", "gitlab", *files,
    ], statuses=(0, 1))
    return [
        (row["location"]["path"], row["location"]["positions"]["begin"]["line"], row["description"])
        for row in json.loads(report or "[]")
    ]


def _lint_diagnostics(root: Path, files: list[str]) -> list[tuple[str, int, str]]:
    if not files:
        return []
    report = _output(root, [
        "uvx", "--from", "ruff==0.12.7", "ruff", "check", "--isolated", "--target-version", "py311",
        "--select", RULES, "--output-format", "json", *files,
    ], statuses=(0, 1))
    return [
        (str(Path(row["filename"]).relative_to(root)), row["location"]["row"], f"{row['code']}: {row['message']}")
        for row in json.loads(report or "[]")
    ]


def _packages(sources: list[str]) -> dict[Path, list[Path]]:
    files = [Path(source) for source in sources]
    directories = {file.parent for file in files if file.name == "__init__.py"}
    packages: dict[Path, list[Path]] = {}
    for file in files:
        owners = [directory for directory in file.parents if directory in directories]
        if owners:
            packages.setdefault(owners[-1], []).append(file)
    return packages


def _imports(node: ast.AST, package: str) -> list[str]:
    if isinstance(node, ast.Import):
        return [alias.name for alias in node.names]
    if not isinstance(node, ast.ImportFrom):
        return []
    prefix = "." * node.level + (node.module or "")
    try:
        module = resolve_name(prefix, package)
    except ImportError:
        return []
    return [module, *(f"{module}.{alias.name}" for alias in node.names)]


def _source_violations(file: Path, package: Path, source: str) -> list[dict[str, str | int]]:
    parts = file.relative_to(package).parts
    if (len(parts) == 1 and parts[0] in PACKAGE_ROOT_FILES) or parts[0] in TEST_DIRS:
        return []
    if len(parts) < 2 or parts[0] not in LAYERS:
        return [{"file": str(file), "line": 1, "error": "Python package module must live in an architecture ring"}]
    ring = LAYERS.index(parts[0])
    findings: list[dict[str, str | int]] = []
    try:
        tree = ast.parse(source, filename=str(file))
    except SyntaxError:
        return findings
    package_name = ".".join((package.name, *parts[:-1]))
    forbidden = tuple(f"{package.name}.{name}" for name in (*LAYERS[ring + 1:], *TEST_DIRS, "__main__"))
    for node in ast.walk(tree):
        for module in _imports(node, package_name):
            if any(module == name or module.startswith(name + ".") for name in forbidden):
                findings.append({"file": str(file), "line": getattr(node, "lineno", 1),
                                 "error": f"{parts[0]} imports {module}"})
            elif ring == 0 and any(module == name or module.startswith(name + ".") for name in DOMAIN_IO):
                findings.append({"file": str(file), "line": getattr(node, "lineno", 1),
                                 "error": f"domain imports I/O module {module}"})
        if ring == 0 and isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id in DOMAIN_EFFECTS:
            findings.append({"file": str(file), "line": node.lineno, "error": f"domain calls {node.func.id}"})
    return findings


def _debt_counts(baseline: dict[str, Any]) -> Counter[tuple[str, str, str]]:
    return Counter({tuple(entry[:3]): entry[3] for entry in baseline["diagnostics"]})


def _moved_files(root: Path, base: str) -> dict[str, str]:
    """The old and new path of every file that moved without a change since the base."""
    report = _output(root, ["git", "diff", "--cached", "--name-status", "--find-renames=100%", "--diff-filter=R", base])
    return dict(line.split("\t")[1:3] for line in report.splitlines())


def _baseline_growth(root: Path, file: str, current: dict[str, Any]) -> list[dict[str, str | int]]:
    base = _output(root, ["git", "merge-base", "HEAD", "origin/dev"], statuses=(0, 1, 128)).strip()
    if not base:
        return []
    previous = _output(root, ["git", "show", f"{base}:{file}"], statuses=(0, 128))
    if not previous:
        return []
    moved = _moved_files(root, base)
    old = json.loads(previous)
    new_files = set(current["legacyPackageFiles"]) - {moved.get(source, source) for source in old["legacyPackageFiles"]}
    known = Counter({(moved.get(source, source), *rest): count for (source, *rest), count in _debt_counts(old).items()})
    new_diagnostics = _debt_counts(current) - known
    return [
        {"file": file, "line": 1, "error": f"Python debt baseline grew for {source}"}
        for source in sorted(new_files | {key[0] for key in new_diagnostics})
    ]


def check(root: Path) -> dict[str, Any]:
    baseline = "clis/ui/python-known.json"
    known = json.loads((root / baseline).read_text(encoding="utf-8"))
    sources = _python_sources(root)
    ui_files = [file for file in sources if file.startswith("clis/ui/")]
    new_files = sorted(set(sources) - set(ui_files) - set(known["legacyPackageFiles"]))
    typed = [file for file in ui_files if "/tests/" not in file]
    diagnostics = _lint_diagnostics(root, [*ui_files, *new_files])
    diagnostics.extend(_type_diagnostics(root, [*typed, *new_files]))
    remaining = _debt_counts(known)
    findings = _baseline_growth(root, baseline, known)
    known_count = 0
    for file, line, message in diagnostics:
        lines = (root / file).read_text(encoding="utf-8").splitlines()
        key = (file, lines[line - 1].strip(), message)
        if remaining[key]:
            remaining[key] -= 1
            known_count += 1
        else:
            findings.append({"file": file, "line": line, "error": message})
    for package, files in _packages(sources).items():
        rings = {file.relative_to(package).parts[0] for file in files}
        missing = sorted(set(RINGS) - rings)
        if missing:
            findings.append({"file": str(package), "line": 1, "error": "Missing Python package rings: " + ", ".join(missing)})
        for file in files:
            findings.extend(_source_violations(file, package, (root / file).read_text(encoding="utf-8")))
    _output(root, [str(root / "node_modules/.bin/tsc"), "-p", "clis/ui/analysis"])
    return {"ok": not findings, "findings": findings, "knownPythonDiagnostics": known_count}
