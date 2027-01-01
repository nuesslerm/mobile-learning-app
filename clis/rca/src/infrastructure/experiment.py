"""Reader experiment composition root, called by wf rca experiment."""

import json
import os
import tempfile
import time
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
CORE = ROOT / "backend/remote-chat-agent/service-core"
REGISTRY = CORE / "experiments"
sys.path.insert(0, str(ROOT))
from libraries.evaluation.python.timing import observe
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


def build() -> Path:
    service = CORE.parent
    subprocess.run(
        [
            os.environ["WF_RUST_BUILD_TOOL"],
            "build",
            "--locked",
            "-j",
            "2",
            "-p",
            "rca-service",
            "--example",
            "reader_experiment",
        ],
        cwd=service,
        check=True,
    )
    metadata = json.loads(
        subprocess.check_output(
            [
                os.environ["WF_RUST_BUILD_TOOL"],
                "metadata",
                "--no-deps",
                "--format-version=1",
            ],
            cwd=service,
        )
    )
    return Path(metadata["target_directory"]) / "debug/examples/reader_experiment"


def invoke(binary: Path, payload: dict, directory: Path) -> dict:
    start = time.monotonic_ns()
    rows = []
    with subprocess.Popen(
        [binary],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env={"PATH": os.defpath},
    ) as child:
        if child.stdin is None or child.stdout is None:
            raise OSError("no stream")
        child.stdin.write(encode(payload).encode())
        child.stdin.close()
        for line in child.stdout:
            rows.append(
                dict(json.loads(line), ms=(time.monotonic_ns() - start) // 1000000)
            )
    receipts = [row["id"] for row in rows if row["event"] == "receipt"]
    require(len(receipts) == 1, "expected one native invocation")
    receipt = receipts[0]
    (directory / (receipt + ".jsonl")).write_text(
        "".join(encode(r) + "\n" for r in rows)
    )
    body = load(directory / (receipt + ".json"))
    stage = payload["stage"]
    require(
        body["model"] == stage["model"] and body["effort"] == stage["effort"],
        "settings mismatch",
    )
    require(body["invocation"] == receipt, "receipt mismatch")
    events = [row["event"] for row in rows]
    response = rows[-1]
    ok = child.returncode == 0 and response["event"] == "final"
    return dict(
        status="complete" if ok else "failed",
        verdict="pass" if ok and not response.get("missing") else "fail",
        text=response.get("text", ""),
        start=start,
        end=time.monotonic_ns(),
        events=events,
        timing=observe(
            rows,
            stage.get("checkpoints", [10, 20, 30, 45, 60, 90]),
            bool(stage.get("clock")),
        ),
        receipt=receipt,
        model=stage["model"],
        effort=stage["effort"],
    )


def smoke(capture: Path, answer: Path, private: Path) -> dict:
    from libraries.evaluation.python.execute import execute

    directory = Path(tempfile.mkdtemp(dir=private.resolve()))
    recorded = answer.read_text().splitlines(True)
    request = load(capture)
    require(
        len(recorded) > 1
        and request["sources"][0]["desktop"]["ax"]
        and request["sources"][0]["image"],
        "expected a recorded hybrid input and multiline reply",
    )
    binary = build()
    prompts = registry()
    graphs = load(REGISTRY / "pipelines.json")
    screen = load(REGISTRY / "screen.json")
    reports = {}

    def replay(
        stage: dict, parents: dict, full: bool = False, failure: bool = False
    ) -> dict:
        upstream = (
            encode({key: v["text"] for key, v in parents.items()}) if parents else ""
        )
        call = dict(
            model=stage["model"],
            effort=stage["parameters"]["effort"],
            replay=str(directory),
            template=prompts[stage["prompt"]]["template"],
            upstream=upstream,
            recorded=recorded,
            failure=failure,
        )
        result = invoke(
            binary, dict(capture=request, stage=call, end_to_end=full), directory
        )
        body = load(directory / (result["receipt"] + ".json"))
        parts = body["parts"]
        wire = body["wire"]
        is_claude = stage["subscription"] == "claude"
        sent = wire["message"]["content"] if is_claude else wire["params"]["input"]
        require(
            sent[0]["text"] == parts[0]["text"] and upstream in sent[0]["text"],
            "upstream mismatch",
        )
        url = parts[1]["url"]
        require(
            (
                sent[1]["source"]["data"] == url.split(",")[1]
                if is_claude
                else sent[1]["url"] == url
            ),
            "missing image",
        )
        if not failure:
            require(
                result["status"] == "complete"
                and body["response"] == "".join(recorded),
                "incomplete reply",
            )
            events = result["events"]
            key = "reader" if full else "parsed"
            require(
                events.count("delta") == len(recorded)
                and events.index(key) < len(events) - 1,
                "no incremental parse",
            )
        return result

    base = manifest(REGISTRY / "screen.json")["candidates"]
    full = replay(base[0]["stages"][0], {}, True)
    failure = replay(base[3]["stages"][0], {}, False, True)
    require(failure["status"] == "failed", "provider failure concealed")
    for name in graphs:
        spec = dict(screen, pipeline=name)
        if name == "checked":
            stages = graphs[name]
            stages[1].update(model="gpt-6.2-sol", parameters=dict(effort="high"))
            stages.append(
                dict(
                    stages[2],
                    id="review",
                    depends=["consistency"],
                    inputs=["$capture", "consistency"],
                    when=dict(stage="consistency", result="pass"),
                )
            )
            stages.append(
                dict(
                    stages[2],
                    id="repair",
                    depends=["consistency"],
                    inputs=["$capture", "consistency"],
                    prompt="repair@1.0.0",
                    when=dict(stage="consistency", result="fail"),
                )
            )
        resolved = resolve(spec, graphs, prompts, MODELS, catalog())["candidates"][0]
        results = execute(resolved["stages"], replay)
        if name == "checked":
            require(
                results["review"]["status"] == "complete"
                and results["repair"]["status"] == "skipped"
                and results["explanation"]["effort"] == "high",
                "condition or override",
            )
        for stage in resolved["stages"]:
            row = results[stage["id"]]
            if row["status"] == "complete":
                require(
                    all(results[p]["end"] <= row["start"] for p in stage["depends"]),
                    "dependency violation",
                )
        if name in ("parallel", "checked", "planned"):
            pair = [results[k] for k in ("solution", "explanation")]
            require(
                max(r["start"] for r in pair) < min(r["end"] for r in pair),
                "no overlap",
            )
        reports[name] = {k: v["status"] for k, v in results.items()}
    return dict(
        live=0,
        readerUpdates=full["events"].count("reader"),
        nativeDeltas=len(recorded),
        replays=len(list(directory.glob("*.json"))),
        failure=failure["status"],
        graphs=reports,
    )


def timing(capture: Path, answer: Path, private: Path) -> dict:
    directory = Path(tempfile.mkdtemp(dir=private.resolve()))
    request = load(capture)
    source = answer.read_text()
    first, rest = source.split("## Code", 1)
    binary = build()
    stage = dict(
        model="gpt-6.2-sol",
        effort="low",
        template="{reader}",
        upstream="",
        replay=str(directory),
        recorded=[first, "## Code" + rest],
        clock=[1000, 90000],
    )
    finished = invoke(
        binary, dict(capture=request, stage=stage, end_to_end=True), directory
    )
    marks = finished["timing"]["checkpoints"]
    require(
        finished["status"] == "complete"
        and finished["verdict"] == "pass"
        and finished["timing"]["finalMs"] == 90000
        and marks[-1]["status"] == "final",
        "late answer discarded",
    )
    require(
        all(s["status"] == "pending" and s["chars"] == len(first) for s in marks[:-1])
        and marks[3]["stalled"],
        "retroactive credit or missed stall",
    )
    stopped = invoke(
        binary,
        dict(capture=request, stage={**stage, "cancel": True}, end_to_end=False),
        directory,
    )
    require(
        stopped["timing"]["terminal"] == "cancelled"
        and stopped["timing"]["finalMs"] is None,
        "cancel classified as completion",
    )
    correction = observe(
        [
            dict(event="delta", ms=1000, text="wrong"),
            dict(event="correction", ms=46000, text="right"),
            dict(event="final", ms=47000),
        ],
        [30, 45, 60],
    )
    require(
        [m["contentHash"] for m in correction["checkpoints"]]
        == [digest("wrong"), digest("wrong"), digest("right")],
        "late correction credited early",
    )
    return dict(
        live=0,
        lateCorrection="only at 60s",
        checkpoints=[(s["second"], s["status"], s["chars"]) for s in marks],
        stalledAt45=marks[3]["stalled"],
        finalScore=finished["verdict"],
        cancelled=stopped["timing"]["terminal"],
    )


def main(args: list[str]) -> dict:
    os.umask(0o077)
    if len(args) == 4 and args[0] == "timing":
        return timing(Path(args[1]), Path(args[2]), Path(args[3]))
    if len(args) == 4 and args[0] == "smoke":
        return smoke(Path(args[1]), Path(args[2]), Path(args[3]))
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
