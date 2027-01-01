"""Reader experiment composition root, called by wf rca experiment."""

import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
CORE = ROOT / "backend/remote-chat-agent/service-core"
REGISTRY = CORE / "experiments"
sys.path.insert(0, str(ROOT))
from libraries.evaluation.python.plan import digest, encode, require, resolve

MODELS = {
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


def main(args: list[str]) -> dict:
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
