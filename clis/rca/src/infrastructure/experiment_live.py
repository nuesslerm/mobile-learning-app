"""One private, resumable Reader study. Provider execution stays in the RCA host."""

import json
import os
from pathlib import Path
import subprocess
from concurrent.futures import ThreadPoolExecutor
from types import ModuleType

from libraries.evaluation.python.ledger import Ledger, fingerprint
from libraries.evaluation.python.plan import digest, encode, require


def environment() -> dict:
    return {
        k: os.environ[k]
        for k in ("PATH", "USER", "HOME", "TMPDIR", "SHELL", "LANG")
        if k in os.environ
    }


def codex() -> dict:
    messages = [
        dict(
            id=1,
            method="initialize",
            params=dict(
                clientInfo=dict(name="rca", title="rca", version="1.0.0"),
                capabilities=dict(experimentalApi=True),
            ),
        ),
        dict(method="initialized", params={}),
        dict(id=2, method="account/rateLimits/read", params={}),
        dict(id=3, method="model/list", params=dict(limit=100, includeHidden=True)),
    ]
    with subprocess.Popen(
        ["codex", "app-server"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        env=environment(),
        cwd="/",
    ) as p:
        if p.stdin is None or p.stdout is None:
            raise OSError("no control stream")
        results = {}
        try:
            for request in messages:
                p.stdin.write(json.dumps(request) + "\n")
                p.stdin.flush()
                if "id" not in request:
                    continue
                for line in p.stdout:
                    r = json.loads(line)
                    if r.get("id") == request["id"]:
                        results[request["id"]] = r.get("result") or {}
                        break
        finally:
            p.terminate()
    return dict(
        models={
            i["model"]: [x["reasoningEffort"] for x in i["supportedReasoningEfforts"]]
            for i in results[3].get("data", [])
            if "sol" in i["model"] or "astra" in i["model"]
        },
        limits={
            k: v
            for k, v in results[2].get("rateLimits", {}).items()
            if k in ["primary", "secondary"]
        },
    )


def claude() -> dict:
    env = environment()
    with subprocess.Popen(
        [
            "claude",
            "--print",
            "--output-format",
            "stream-json",
            "--input-format",
            "stream-json",
            "--verbose",
            "--strict-mcp-config",
            "--tools",
            "",
            "--model",
            "claude-sonnet-5-5",
            "--effort",
            "low",
        ],
        env=env,
        cwd="/",
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    ) as p:
        if p.stdin is None or p.stdout is None:
            raise OSError("no control stream")
        try:
            p.stdin.write(
                json.dumps(
                    dict(
                        type="control_request",
                        request_id="plan",
                        request=dict(subtype="initialize"),
                    )
                )
                + "\n"
            )
            p.stdin.flush()
            for line in p.stdout:
                r = json.loads(line)
                if r.get("type") == "control_response":
                    data = r["response"].get("response", {})
                    return {
                        m["displayName"]: m.get("supportedEffortLevels", [])
                        for m in data.get("models", [])
                        if m["value"] == "sonnet"
                    }
        finally:
            p.terminate()
    return {}


def access() -> dict:
    def cli(*args: str) -> str:
        return subprocess.check_output(
            args, env=environment(), text=True, cwd="/", stderr=subprocess.STDOUT
        ).strip()

    require(
        "ChatGPT" in cli("codex", "login", "status"), "need Codex subscription login"
    )
    auth = json.loads(cli("claude", "auth", "status", "--json"))
    require(
        auth.get("loggedIn") and auth.get("authMethod") == "claude.ai",
        "need Claude Code subscription login",
    )
    cx = codex()
    return dict(
        models={
            k: v
            for k, v in cx["models"].items()
            if k in ("gpt-6.2-sol", "gpt-6.3-astra")
        }
        | {"claude-sonnet-5-5": claude().get("Sonnet 5.5", [])},
        versions={sub: cli(sub, "--version") for sub in ("claude", "codex")},
        limits=cx["limits"],
        claudeQuota="unknown until provider reports utilization",
    )


def quota(ledger: Ledger, sub: str) -> list:
    if sub == "codex":
        return [
            dict(name=k, remaining=100 - w["usedPercent"], reset=w.get("resetsAt"))
            for k, w in codex()["limits"].items()
            if w and "usedPercent" in w
        ]
    windows = {}
    with ledger.transaction() as db:
        records = db.execute(
            "SELECT key FROM calls WHERE sub=? AND ended IS NOT NULL ORDER BY ended",
            (sub,),
        ).fetchall()
    for rec in records:
        for w in json.loads((ledger.path / (rec["key"] + ".json")).read_bytes()).get(
            "windows", []
        ):
            if not isinstance(w, dict):
                continue
            name = w.get("rateLimitType", "unknown")
            val = w.get("utilization")
            remaining = (
                100 - 100 * val
                if isinstance(val, (int, float)) and 0 <= val <= 1
                else None
            )
            if w.get("status") in ("rejected", "allowed_warning"):
                remaining = 0
            windows[name] = dict(
                name=name, remaining=remaining, reset=w.get("resetsAt")
            )
    return list(windows.values())


def prepare(api: ModuleType, ledger: Ledger, inputs: Path) -> dict:
    root = ledger.path
    plan = api.manifest(api.REGISTRY / "screen.json")
    plan["access"] = access()
    plan["inputs"] = {}
    for candidate in plan["candidates"]:
        require(
            candidate["effort"] in plan["access"]["models"].get(candidate["model"], []),
            "unsupported effort",
        )
    for case in plan["cases"]:
        for step in (1, 2):
            name = f"{case}-{step}.json"
            capture = api.load(inputs / name)
            require(
                capture["sources"][0]["desktop"]["ax"]
                and capture["sources"][0]["image"],
                "need hybrid input",
            )
            plan["inputs"][name] = digest(capture)
            dest = root / name
            if dest.exists():
                require(digest(api.load(dest)) == digest(capture), "capture changed")
            else:
                dest.write_text(encode(capture))
    path = root / "plan.json"
    if path.exists():
        saved = api.load(path)
        require(
            saved["inputs"] == plan["inputs"]
            and saved["candidates"] == plan["candidates"],
            "study already prepared",
        )
        plan = saved
    else:
        with path.open("x") as f:
            f.write(encode(plan))
    return dict(live=0, plan=plan)


def run(api: ModuleType, args: list) -> dict:
    root = Path(args[1]).resolve()
    ledger = Ledger(root)
    if args[0] == "prepare":
        require(len(args) == 3, "prepare <study> <inputs>")
        return prepare(api, ledger, Path(args[2]))
    plan = api.load(root / "plan.json")
    if args[0] == "results":
        return results(api, ledger, plan)
    return screen(api, ledger, plan, args)


def screen(api: ModuleType, ledger: Ledger, plan: dict, args: list) -> dict:
    require(args[2:] in (["pilot"], ["all"]), "screen <study> pilot|all")
    binary = api.build()
    root = ledger.path
    prompts = api.registry()
    settings = access()
    require(settings["versions"] == plan["access"]["versions"], "CLI changed")
    runtime = dict(
        contract=plan["contract"], versions=settings["versions"], mode="isolated"
    )
    trial = api.manifest(api.REGISTRY / "screen.json")
    require(trial["candidates"] == plan["candidates"], "prompt or settings changed")
    tasks = [
        (case, c)
        for case in plan["cases"]
        for c in sorted(
            plan["candidates"],
            key=lambda c: ["low", "medium", "high"].index(c["effort"]),
        )
    ]
    if args[-1] == "pilot":
        tasks = tasks[:2]

    def worker(sub: str) -> list:
        log = []
        for case, candidate in tasks:
            stage = candidate["stages"][0]
            if stage["subscription"] != sub:
                continue
            require(
                candidate["effort"] in settings["models"].get(candidate["model"], []),
                "model unavailable",
            )
            name = case + "-1.json"
            capture = api.load(root / name)
            require(digest(capture) == plan["inputs"][name], "input changed")
            key = fingerprint(stage, [plan["inputs"][name]], {}, 1, runtime)
            with ledger.transaction() as db:
                if db.execute(
                    "SELECT 1 FROM calls WHERE key=? AND state!='running'", (key,)
                ).fetchone():
                    continue
            meta = dict(
                case=case,
                inputHash=plan["inputs"][name],
                step=1,
                repetition=1,
                revision=trial["revision"],
                candidate=candidate["id"],
                runtime=runtime,
            )
            slot = ledger.admit(
                "exploration",
                key,
                stage,
                plan["budget"],
                plan["reserve"],
                quota(ledger, sub),
                api.MODELS[candidate["model"]]["tokens"],
                meta,
            )
            if slot["status"] != "admitted":
                log.append(dict(status=slot["status"]))
                break
            call = dict(
                admission=key,
                model=candidate["model"],
                effort=candidate["effort"],
                replay=str(root),
                template=prompts[stage["prompt"]]["template"],
                upstream="",
                recorded=[],
                checkpoints=candidate["checkpoints"],
            )
            result: dict
            try:
                result = api.invoke(
                    binary, dict(stage=call, capture=capture, end_to_end=False), root
                )
            except (
                OSError,
                ValueError,
                TypeError,
                KeyError,
                subprocess.SubprocessError,
            ) as err:
                result = dict(
                    status="failed", verdict="error", error=type(err).__name__
                )
            ledger.finish(key, result)
            log.append(
                dict(
                    key=key,
                    status=result["status"],
                    receipt=result.get("receipt"),
                    tokens=result.get("tokens"),
                    identities=result.get("identities"),
                    ms=result.get("timing", {}).get("finalMs"),
                )
            )
            if result["status"] != "complete" or "rerouted" in result["events"]:
                break
        return log

    with ThreadPoolExecutor(max_workers=2) as pool:
        batches = list(pool.map(worker, ["claude", "codex"]))
    return dict(batches=batches, usage=ledger.summary("exploration"))


def results(api: ModuleType, ledger: Ledger, plan: dict) -> dict:
    from libraries.evaluation.python.score import score
    from libraries.evaluation.python.summary import summarize
    from experiment_checks import verify, algorithms, worker_checks

    verify()
    binary = api.build()
    cases = api.ROOT / "docs/plans/rca-reader/captures"
    tests = {
        r["id"]: r.get("checks", []) for r in api.load(cases / "pilot.json")["cases"]
    }
    tests.update(
        {r["id"]: r.get("vectors", []) for r in api.load(cases / "expanded/cases.json")}
    )
    with ledger.transaction() as db:
        records = db.execute("SELECT * FROM calls ORDER BY started").fetchall()
    rows = []
    for record in records:
        meta = json.loads(record["meta"])
        stage = meta["stage"]
        if record["state"] == "running":
            continue
        output = ledger.path / (record["key"] + ".json")
        result = api.load(output) if output.is_file() else {}
        require(
            not result or digest(result) == record["output_hash"],
            "saved result changed",
        )
        task = meta["case"]
        timing = result.get("timing", {})
        text = result.get("text") or ""
        raw_missing = result.get("missing")
        normalized = json.loads(
            subprocess.check_output(
                [binary, "inspect"], input=text.encode(), env={"PATH": os.defpath}
            )
        )
        code = normalized["code"] or ""
        formatted = normalized["text"]
        complete = record["state"] == "complete"
        identities = result.get("identities", [])
        identified = identities == [stage["model"]] and "rerouted" not in result.get(
            "events", []
        )
        step = meta["step"]
        design = task == "workers"
        data = dict(
            candidate=stage["model"],
            kind="design" if design else "algorithm",
            step=step,
            completionMs=timing.get("finalMs"),
            generated=complete and identified,
            structure=complete and normalized["missing"] == [],
        )
        checks = []
        if complete and code:
            if design:
                checks = worker_checks(text, step)
                data["requirements"] = checks
            else:
                checks, interface = algorithms(task, code, tests[task])
                data.update(algorithm=checks, interface=interface)
        card = score(data)
        receipt = record["receipt"]
        if receipt:
            request = api.load(ledger.path / (receipt + ".json"))
            require(
                request["model"] == stage["model"]
                and request["effort"] == stage["parameters"]["effort"],
                "receipt mismatch",
            )
            require(
                not complete
                or (request["response"] == text and len(request["parts"]) >= 2),
                "incomplete receipt",
            )
        rows.append(
            dict(
                id=record["key"],
                model=stage["model"],
                actual=identities,
                effort=stage["parameters"]["effort"],
                task=task,
                variant="hybrid",
                pipeline="Combined",
                prompt=stage["prompt"] + " · " + stage["revision"][:8],
                promptHash=stage["revision"],
                inputHash=meta["inputHash"],
                match=digest([meta["inputHash"], step, meta["repetition"]]),
                rep=meta["repetition"],
                first=timing.get("firstTextMs"),
                codeAvailableMs=result.get("usableMs"),
                tokens=record["used"],
                card=card,
                checks=checks,
                receipt=receipt,
                state=record["state"],
                startedNs=str(record["started"]),
                endedNs=str(record["ended"]),
                missing=normalized["missing"],
                rawMissing=raw_missing,
                formattedHash=digest(formatted),
                outputHash=record["output_hash"],
                revision=meta["revision"],
                phase=record["phase"],
                thresholds=[
                    dict(
                        second=c["second"],
                        status=c["status"],
                        stalled=c["stalled"],
                        chars=c["chars"],
                    )
                    for c in timing.get("checkpoints", [])
                ],
            )
        )
    return dict(
        rows=rows,
        summary=summarize(rows),
        usage=ledger.summary("exploration"),
        definition=plan["definition"],
        versions=plan["access"]["versions"],
        contract=plan["contract"],
    )
