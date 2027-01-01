"""Invoke the TypeScript compiler tool and decode its JSON response."""

import json
from pathlib import Path
import subprocess
from typing import Any, cast


_ANALYSIS = Path(__file__).resolve().parents[1] / "analysis"
_ANALYZER = _ANALYSIS / "src" / "cli.mts"
EXCLUDED = _ANALYSIS / "excluded-screens.json"


def _invoke(verb: str, *args: str, document: dict[str, Any] | None = None) -> dict[str, Any]:
    try:
        result = subprocess.run(
            ["node", "--experimental-strip-types", str(_ANALYZER), verb, *args],
            input=json.dumps(document) if document is not None else None,
            capture_output=True, text=True, timeout=120, check=False,
        )
    except subprocess.TimeoutExpired as error:
        raise ValueError(f"{verb} analysis exceeded 120 seconds") from error
    if result.returncode:
        raise ValueError(result.stderr.strip() or f"{verb} analysis failed")
    return cast(dict[str, Any], json.loads(result.stdout))


def interaction_map(root: Path, app: Path) -> dict[str, Any]:
    return _invoke("map", str(root.resolve()), str(app))


def screens(root: Path, app: Path, excluded: list[dict[str, str]], states: int | None) -> dict[str, Any]:
    return _invoke("screens", str(root.resolve()), str(app), document={"mapping": interaction_map(root, app), "excluded": excluded, **({} if states is None else {"states": states})})


def plan(mapping: dict[str, Any]) -> dict[str, Any]:
    return _invoke("contracts", document=mapping)
