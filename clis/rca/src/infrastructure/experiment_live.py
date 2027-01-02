"""One private, resumable Reader study. Provider execution stays in the RCA host."""

import json
import os
from pathlib import Path
import subprocess
from sqlite3 import Row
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
        fastModels=[
            i["model"]
            for i in results[3].get("data", [])
            if "fast" in (i.get("additionalSpeedTiers") or [])
        ],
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
        fastModels=cx["fastModels"],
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


def run(api: ModuleType, args: list, *, include_answers: bool = False) -> dict:
    root = Path(args[1]).resolve()
    ledger = Ledger(root)
    if args[0] == "prepare":
        require(len(args) == 3, "prepare <study> <inputs>")
        return prepare(api, ledger, Path(args[2]))
    if args[0] == "results" and (root / "trials").is_dir():
        import experiment_trial

        return experiment_trial.results(api,root,include_answers)
    plan = api.load(root / "plan.json")
    if args[0] == "investigate":
        return investigate(api, ledger, plan, args)
    if args[0] in ("teach", "refine", "diagram"):
        return teaching(api, ledger, plan, args)
    if args[0] == "optimize":
        return optimize(api, ledger, plan, args)
    if args[0] == "review":
        require(len(args) == 4, "review <study> <revision> <frames>")
        return review(api, ledger, plan, args[2], Path(args[3]))
    if args[0] == "replay":
        require(len(args) == 4, "replay <study> <receipt> <new-home>")
        return replay(api, ledger, args[2], Path(args[3]))
    if args[0] == "results":
        return results(api, ledger, plan, include_answers=include_answers)
    return screen(api, ledger, plan, args)


def investigate(api: ModuleType, ledger: Ledger, original: dict, args: list) -> dict:
    design = args[2:3] == ["design"]
    if design:
        args = args[:2] + args[3:]
    rerender = design and args[2:3] == ["rerender"]
    require(
        args[2:] in (["plan"], ["run"])
        or (len(args) == 4 and (args[2] == "judge" or rerender)),
        "investigate <study> [design] plan|run|judge <frames>",
    )
    current = api.manifest(api.REGISTRY / "screen.json")
    require(current["contract"] == original["contract"], "contract changed")
    plan = dict(current, inputs=original["inputs"], access=original["access"])
    phase = "design" if design else "investigation"
    cases = ["workers"] if design else ["water", "oranges", "workers"]
    settings: dict = dict(phase=phase, budget=6 if design else 12, cases=cases)
    tasks = []
    for case in cases:
        for model, effort in (("claude-sonnet-5-5", "medium"), ("gpt-6.2-sol", "low")):
            if case == "water" and model == "gpt-6.2-sol":
                continue
            (base,) = [
                c
                for c in current["candidates"]
                if (c["model"], c["effort"]) == (model, effort)
            ]
            stage = base["stages"][0]
            if model == "gpt-6.2-sol" and case == "oranges":
                stage = dict(stage, parameters=dict(stage["parameters"], fast=True))
            for step in [1, 2] if case == "workers" else [1]:
                tasks.append(
                    (case, dict(base, id=digest(stage), stages=[stage]), step, 1)
                )
    proposal = dict(
        variants=tasks,
        inputs=plan["inputs"],
        rubrics=[
            digest((api.REGISTRY / (name + "-v1.txt")).read_text())
            for name in ("visual", "algorithm-visual")
        ],
    )
    if args[2] == "plan":
        return dict(
            proposal=proposal, answers=len(tasks), reviews=2 if design else 5, live=0
        )
    pin = ledger.path / (phase + ".json")
    if args[2] == "run" and not pin.exists():
        with pin.open("x") as f:
            f.write(encode(proposal))
    require(digest(api.load(pin)) == digest(proposal), "investigation changed")
    if args[2] == "run":
        return screen(api, ledger, plan, args, proposal, settings)
    with ledger.transaction() as db:
        records = db.execute(
            "SELECT phase,receipt,meta FROM calls WHERE state='complete' AND phase IN ('teaching',?)",
            (phase,),
        ).fetchall()
    pairs = []
    for case, candidate, step, _ in tasks:
        if case == "workers" and step == 1:
            continue

        def matches(row: Row) -> bool:
            meta = json.loads(row["meta"])
            stage = meta["stage"]
            if (
                meta["case"] != case
                or stage["id"] != "answer"
                or stage["model"] != candidate["model"]
                or meta["step"] != step
            ):
                return False
            if row["phase"] == phase:
                return (
                    meta["proposal"] == digest(proposal)
                    and meta["candidate"] == candidate["id"]
                )
            return (
                case != "workers"
                and meta["inputHash"] == plan["inputs"][case + "-1.json"]
                and stage["prompt"] == "answer@1.1.0"
                and stage["parameters"] == candidate["stages"][0]["parameters"]
            )

        selected = [r for r in records if matches(r)]
        (target,) = [r["receipt"] for r in selected if r["phase"] == phase]
        controls = [r["receipt"] for r in selected if r["phase"] == "teaching"]
        require(
            len(controls) == int(case != "workers"),
            "need one matched algorithm control",
        )
        pairs.append((target, next(iter(controls), None)))
    if rerender:
        settings = dict(settings, phase="design-layout", budget=2)
    return dict(
        reviews=[
            review(
                api,
                ledger,
                plan,
                target,
                Path(args[3]),
                control,
                dict(settings, variants=True),
            )
            for target, control in pairs
        ]
    )


def teaching(api: ModuleType, ledger: Ledger, plan: dict, args: list) -> dict:
    require(
        args[2:] in (["plan"], ["run"])
        or (
            len(args) == 4
            and (args[2] == "judge" or (args[0] == "diagram" and args[2] == "rerender"))
        ),
        f"{args[0]} <study> plan|run|judge <frames>",
    )
    prompts = api.registry()
    refine = args[0] != "teach"
    diagram = args[0] == "diagram"
    settings = api.load(
        api.REGISTRY / (args[0] + ".json" if refine else "teaching.json")
    )
    phase = settings.get("phase", "teaching")
    variants = []
    for spec in settings["variants"]:
        matches = [
            c
            for c in plan["candidates"]
            if c["model"] == spec["model"] and c["effort"] == spec["effort"]
        ]
        require(len(matches) == 1, "expected one matching model and effort")
        base = matches[0]
        prompt = spec["prompt"]
        stage = dict(
            base["stages"][0], prompt=prompt, revision=prompts[prompt]["digest"]
        )
        if "fast" in spec:
            require(
                base["model"] == "gpt-6.2-sol" and isinstance(spec["fast"], bool),
                "unsupported speed setting",
            )
            stage["parameters"] = dict(stage["parameters"], fast=spec["fast"])
        variants.append(dict(base, id=digest(stage), stages=[stage]))
    count = 2 if diagram else 4
    if refine:
        require(
            phase == ("diagram" if diagram else "refinement")
            and settings["repetition"] == (6 if diagram else 5)
            and settings["budget"] == count + count // 2
            and len(variants) == count,
            "invalid refinement settings",
        )
        prompt = "answer@1.3.0" if diagram else "answer@1.2.0"
        for a, b in zip(settings["variants"][::2], settings["variants"][1::2]):
            require(
                dict(a, prompt=prompt) == b and a["prompt"] == "answer@1.1.0",
                "unmatched prompt settings",
            )
        require(
            {v["stages"][0]["subscription"] for v in variants}
            == ({"codex"} if diagram else {"claude", "codex"}),
            "unexpected subscriptions",
        )
    else:
        speeds = [v for v in settings["variants"] if "fast" in v]
        require(
            len(speeds) == 2
            and {v["fast"] for v in speeds} == {True, False}
            and dict(speeds[0], fast=True) == dict(speeds[1], fast=True)
            and all(
                v["model"] == "claude-sonnet-5-5"
                for v in settings["variants"]
                if "fast" not in v
            ),
            "expected two Sonnet prompts and a matched Sol speed comparison",
        )
    cases = settings["cases"]
    require(
        len(variants) == len({v["id"] for v in variants}) == count
        and len(cases) == len(set(cases)) == (1 if refine else 2)
        and set(cases) <= set(plan["cases"]),
        "unexpected settings or unmatched cases",
    )
    require(
        refine or (settings["repetition"] > 3 and settings["budget"] == 12),
        "unexpected repetition or budget",
    )
    proposal = dict(
        settings=settings,
        variants=variants,
        rubric=digest((api.REGISTRY / "algorithm-visual-v1.txt").read_text()),
    )
    if args[2] == "plan":
        return dict(
            proposal=proposal,
            live=0,
            answers=len(cases) * count,
            reviews=len(cases) * count // 2,
        )
    if args[2] == "run":
        return screen(api, ledger, plan, args, proposal, settings)
    with ledger.transaction() as db:
        records = db.execute(
            "SELECT receipt,meta FROM calls WHERE phase=? AND state='complete'",
            (phase,),
        ).fetchall()
    lookup = {}
    for row in records:
        meta = json.loads(row["meta"])
        if meta.get("proposal") == digest(proposal):
            lookup[meta["case"], meta["candidate"]] = row["receipt"]
    require(len(lookup) == count * len(cases), "need complete matched answers")
    pairs = []
    for i, case in enumerate(cases):
        for sub in ("codex",) if diagram else ("claude", "codex"):
            group = [
                lookup[case, v["id"]]
                for v in variants
                if v["stages"][0]["subscription"] == sub
            ]
            require(len(group) == 2, "need two settings per subscription")
            pairs.append(group[::-1] if i else group)
    if args[2] == "rerender":
        settings = dict(settings, phase="rerender", budget=1)
    return dict(
        reviews=[
            review(api, ledger, plan, b, Path(args[3]), a, settings) for a, b in pairs
        ]
    )


def optimization(api: ModuleType, ledger: Ledger, plan: dict) -> tuple:
    from libraries.evaluation.python.decision import Decisions, propose

    config = api.load(api.REGISTRY / "optimization.json")
    candidates = [
        c
        for c in plan["candidates"]
        if (c["model"], c["effort"]) == (config["model"], config["effort"])
    ]
    require(len(candidates) == 1, "need one baseline")
    before = candidates[0]
    key = config["prompt"]
    prompts = api.registry()
    require(key in prompts and len(before["stages"]) == 1, "unknown prompt or pipeline")
    stage = dict(before["stages"][0], prompt=key, revision=prompts[key]["digest"])
    after: dict = dict(before, stages=[stage])
    after["id"] = digest(
        {k: after[k] for k in ("model", "effort", "variant", "stages")}
    )
    rep = config["repetition"]
    require(
        type(rep) is int and rep > 2 and config["cases"] == ["water", "oranges"],
        "need fresh matched inputs",
    )
    pairs = [
        digest([plan["inputs"][case + "-1.json"], 1, rep]) for case in config["cases"]
    ]
    change = propose(before, after, config["hypothesis"], pairs)
    engine = Decisions(ledger, before)
    return engine, change, config


def optimize(api: ModuleType, ledger: Ledger, plan: dict, args: list) -> dict:
    require(
        args[2:] in (["plan"], ["run"], ["decide"])
        or len(args) == 4
        and args[2] == "judge",
        "optimize <study> plan|run|judge <frames>|decide",
    )
    engine, change, config = optimization(api, ledger, plan)
    key = digest(change)
    if args[2] == "plan":
        return dict(proposal=change, id=key, budget=config["budget"], live=0)
    with ledger.transaction() as db:
        past = db.execute(
            "SELECT decision FROM proposals WHERE id=?", (key,)
        ).fetchone()
        if past and past["decision"]:
            return dict(decision=json.loads(past["decision"]), live=0)
    engine.register(change)
    if args[2] == "run":
        return screen(api, ledger, plan, args, change, config)
    report = results(api, ledger, plan)
    rows = [
        row
        for row in report["rows"]
        if row["phase"] == "routine" and row.get("proposal") == key
    ]
    receipt_pairs = []
    observations = []
    for i, match in enumerate(change["window"]):
        pair = []
        for side in ["before", "after"] if i % 2 == 0 else ["after", "before"]:
            target = change[side]
            line = [
                r
                for r in rows
                if r["match"] == match and r["candidate"] == target["id"]
            ]
            if not line:
                continue
            require(len(line) == 1, "duplicate observation")
            row = line[0]
            require(
                row["promptHash"] == target["stages"][0]["revision"]
                and row["model"] == target["model"]
                and row["effort"] == target["effort"],
                "candidate mismatch",
            )
            pair.append(row["receipt"])
            observations.append(
                dict(
                    config=side,
                    identity=digest(target),
                    match=match,
                    card=dict(row["card"], usableMs=row["codeAvailableMs"]),
                )
            )
        if len(pair) == 2 and all(pair):
            receipt_pairs.append(pair)
    if args[2] == "judge":
        require(len(receipt_pairs) == len(change["window"]), "need all matched pairs")
        return dict(
            reviews=[
                review(api, ledger, plan, b, Path(args[3]), a, config)
                for a, b in receipt_pairs
            ]
        )
    remaining = config["budget"] - sum(s["calls"] for s in report["routineUsage"])
    decision = engine.decide(key, observations, remaining)
    return dict(
        decision=decision,
        observations=observations,
        usage=report["routineUsage"],
        live=0,
    )


def screen(
    api: ModuleType,
    ledger: Ledger,
    plan: dict,
    args: list,
    change: dict | None = None,
    config: dict | None = None,
) -> dict:
    phase = "routine" if change else "exploration"
    if not change:
        require(
            args[2:] in (["pilot"], ["all"], ["finalists"]),
            "screen <study> pilot|all|finalists",
        )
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
        (case, c, 1, 1)
        for case in plan["cases"]
        for c in sorted(
            plan["candidates"],
            key=lambda c: ["low", "medium", "high"].index(c["effort"]),
        )
    ]
    if args[-1] == "pilot":
        tasks = tasks[:2]
    if args[-1] == "finalists":
        finalists = api.load(api.REGISTRY / "finalists.json")
        tasks = [
            (case, c, step, rep)
            for step, rep in [(2, 1), (1, 2)]
            for case, c, _, _ in tasks
            if finalists.get(c["model"]) == c["effort"]
        ]
        require(len(tasks) == 16, "unexpected finalist plan")

    if change and config and args[0] == "investigate":
        require("gpt-6.2-sol" in settings["fastModels"], "Fast unavailable")
        phase = config["phase"]
        tasks = change["variants"]
    elif change and config and args[0] in ("teach", "refine", "diagram"):
        phase = config.get("phase", "teaching")
        require("gpt-6.2-sol" in settings["fastModels"], "Fast unavailable")
        tasks = [
            (case, c, 1, config["repetition"])
            for i, case in enumerate(config["cases"])
            for c in (change["variants"] if not i else reversed(change["variants"]))
        ]
    elif change and config:
        tasks = [
            (case, change[side], 1, config["repetition"])
            for i, case in enumerate(config["cases"])
            for side in (["before", "after"] if i % 2 == 0 else ["after", "before"])
        ]

    def worker(sub: str) -> list:
        log = []
        for case, candidate, step, rep in tasks:
            require(len(candidate["stages"]) == 1, "use trial for multi-stage graphs")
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
            history = [plan["inputs"][name]]
            prior = None
            parent = {}
            if step == 2:
                first = fingerprint(stage, history, {}, 1, runtime)
                with ledger.transaction() as db:
                    row = db.execute(
                        "SELECT state,output_hash FROM calls WHERE key=?", (first,)
                    ).fetchone()
                require(
                    row and row["state"] == "complete", "missing baseline for revision"
                )
                result1 = api.load(root / (first + ".json"))
                require(digest(result1) == row["output_hash"], "baseline changed")
                parent["answer"] = dict(key=first, outputHash=row["output_hash"])
                prior = result1["text"]
                second = case + "-2.json"
                extra = api.load(root / second)
                require(digest(extra) == plan["inputs"][second], "follow-up changed")
                capture["sources"].extend(extra["sources"])
                history.append(plan["inputs"][second])
            key = fingerprint(stage, history, parent, rep, runtime)
            with ledger.transaction() as db:
                if db.execute(
                    "SELECT 1 FROM calls WHERE key=? AND state!='running'", (key,)
                ).fetchone():
                    continue
            meta = dict(
                case=case,
                inputHash=history[0] if step == 1 else digest(history),
                history=history,
                parent=parent,
                step=step,
                repetition=rep,
                revision=trial["revision"],
                proposal=digest(change) if change else None,
                candidate=candidate["id"],
                load=os.getloadavg()[0],
                runtime=runtime,
            )
            slot = ledger.admit(
                phase,
                key,
                stage,
                config["budget"] if config else plan["budget"],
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
                fast=stage["parameters"].get("fast"),
                replay=str(root),
                template=prompts[stage["prompt"]]["template"],
                upstream="",
                recorded=[],
                checkpoints=candidate["checkpoints"],
            )
            result: dict
            try:
                result = api.invoke(
                    binary,
                    dict(stage=call, capture=capture, prior=prior, end_to_end=False),
                    root,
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
            result["loadEnd"] = os.getloadavg()[0]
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
    return dict(batches=batches, usage=ledger.summary(phase))


def assessments(api: ModuleType, ledger: Ledger, records: list) -> tuple[dict, list]:
    reviews = {}
    details = []
    for row in records:
        meta = json.loads(row["meta"])
        stage = meta["stage"]
        if stage["id"] != "visual" or row["state"] != "complete":
            continue
        output = api.load(ledger.path / (row["key"] + ".json"))
        require(digest(output) == row["output_hash"], "review changed")
        require(output["identities"] == [stage["model"]], "judge not confirmed")
        body = api.load(ledger.path / (row["receipt"] + ".json"))
        require(
            [
                digest(
                    dict(
                        id=uid + name, kind="image", text=name, at=0, image=part["url"]
                    )
                )
                for (uid, name), part in zip(
                    [
                        (id_, frame)
                        for id_ in meta["judges"]
                        for frame in ("answer.png", "review-answer-fullscreen.png")
                    ],
                    body["parts"][1:],
                    strict=True,
                )
            ]
            == meta["hashes"],
            "missing review images",
        )
        try:
            grades = json.loads(
                output["text"].strip().removeprefix("```json").removesuffix("```")
            )
        except json.JSONDecodeError:
            grades = []
        if not isinstance(grades, list) or len(grades) != 2:
            continue
        for uid, grade in zip(meta["judges"], grades, strict=True):
            if not isinstance(grade, dict) or not all(
                type(grade.get(field)) is bool
                for field in ("diagram", "glanceable", "pass")
            ):
                continue
            summary = dict(
                identity=stage["model"],
                evidence=row["receipt"],
                **{"pass": grade["pass"] and grade["diagram"] and grade["glanceable"]},
            )
            if row["phase"] == "investigation" and meta.get("control") == uid:
                continue
            layout = row["phase"] in ("rerender", "design-layout")
            if not layout:
                reviews.setdefault(uid, []).append(summary)
            details.append(
                dict(
                    target=uid,
                    rerender=layout,
                    **summary,
                    reason=grade.get("reason"),
                    diagram=grade["diagram"],
                    glanceable=grade["glanceable"],
                    key=row["key"],
                    tokens=row["used"],
                    effort=stage["parameters"]["effort"],
                    hashes=meta["hashes"],
                )
            )
    return reviews, details


def answer_sections(formatted: str, code: str) -> dict:
    allowed = {"Answer", "Cost", "Example", "Takeaway", "Walkthrough"}
    sections = {}
    for block in ("\n" + formatted).split("\n## ")[1:]:
        name, _, content = block.partition("\n")
        if name.strip() in allowed and content.strip():
            sections[name.strip()] = content.strip()
    return dict(code=code, explanation=sections)


def results(
    api: ModuleType, ledger: Ledger, plan: dict, *, include_answers: bool = False
) -> dict:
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
    reviews, details = assessments(api, ledger, records)
    rows = []
    for record in records:
        meta = json.loads(record["meta"])
        stage = meta["stage"]
        if record["state"] == "running" or stage["id"] == "visual":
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
        receipt = record["receipt"]
        data["visual"] = reviews.get(receipt, [])
        if step == 2:
            parent = meta["parent"]["answer"]
            previous = next(r for r in rows if r["id"] == parent["key"])
            before = api.load(ledger.path / (previous["id"] + ".json"))
            require(digest(before) == parent["outputHash"], "parent changed")
            data.update(
                previous=previous["card"]["correctness"],
                needed=task != "water",
                changed=code != before.get("code"),
            )
            if design:
                data.update(
                    retained=all(checks[:4]) if checks else False,
                    applied=all(checks[4:]) if checks else False,
                )
            else:
                data.update(
                    retained=all(checks) and data.get("interface") is True,
                    applied=all(checks) and bool(checks),
                )
        card = score(data)
        if receipt:
            request = api.load(ledger.path / (receipt + ".json"))
            require(
                (
                    "fast" not in stage["parameters"]
                    or request["wire"]["params"].get("serviceTier")
                    == ("fast" if stage["parameters"]["fast"] else None)
                )
                and request["model"] == stage["model"]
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
                prompt=stage["prompt"]
                + " · "
                + stage["revision"][:8]
                + (" · Fast" if stage["parameters"].get("fast") else ""),
                **(
                    dict(
                        loadStart=meta.get("load"),
                        loadEnd=result.get("loadEnd"),
                        fast=stage["parameters"].get("fast"),
                    )
                    if record["phase"]
                    in ("teaching", "refinement", "diagram", "investigation", "design")
                    else {}
                ),
                promptHash=stage["revision"],
                inputHash=meta["inputHash"],
                match=digest([meta["inputHash"], step, meta["repetition"]]),
                rep=meta["repetition"],
                first=timing.get("firstTextMs"),
                codeAvailableMs=result.get("usableMs"),
                tokens=record["used"],
                card=card,
                checks=checks,
                parent=meta.get("parent"),
                history=meta.get("history", [meta["inputHash"]]),
                receipt=receipt,
                state=record["state"],
                startedNs=str(record["started"]),
                endedNs=str(record["ended"]),
                missing=normalized["missing"],
                rawMissing=raw_missing,
                **(dict(recovered=True) if result.get("recovered") else {}),
                **(
                    dict(answer=answer_sections(formatted, code))
                    if include_answers
                    else {}
                ),
                formattedHash=digest(formatted),
                outputHash=record["output_hash"],
                revision=meta["revision"],
                phase=record["phase"],
                proposal=meta.get("proposal"),
                candidate=meta["candidate"],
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
        judgments=details,
        usage=ledger.summary("exploration"),
        routineUsage=ledger.summary("routine"),
        teachingUsage=ledger.summary("teaching"),
        refinementUsage=ledger.summary("refinement"),
        diagramUsage=ledger.summary("diagram"),
        rerenderUsage=ledger.summary("rerender"),
        investigationUsage=ledger.summary("investigation"),
        designUsage=ledger.summary("design"),
        designLayoutUsage=ledger.summary("design-layout"),
        definition=plan["definition"],
        versions=plan["access"]["versions"],
        contract=plan["contract"],
    )


def replay(api: ModuleType, ledger: Ledger, receipt: str, home: Path) -> dict:
    """Materialize an offline Reader snapshot in a fresh service home."""
    binary = api.build()
    with ledger.transaction() as db:
        target = db.execute(
            "SELECT * FROM calls WHERE receipt=? AND state='complete'", (receipt,)
        ).fetchone()
        require(target, "unknown completed receipt")
        meta = json.loads(target["meta"])
        entries = [target]
        if meta["step"] == 2:
            entries.insert(
                0,
                db.execute(
                    "SELECT * FROM calls WHERE key=?",
                    (meta["parent"]["answer"]["key"],),
                ).fetchone(),
            )
    require(not home.exists(), "use a fresh service home")
    state = home / ".local/state/rca"
    images = state / "problems.sources"
    images.mkdir(mode=0o700, parents=True)
    answers = []
    shared = entries[0]["receipt"]
    for row in entries:
        uid = row["receipt"]
        output = api.load(ledger.path / (row["key"] + ".json"))
        require(digest(output) == row["output_hash"], "saved observation changed")
        formatted = json.loads(
            subprocess.check_output(
                [binary, "inspect"],
                input=output["text"].encode(),
                env={"PATH": os.defpath},
            )
        )
        require(not formatted["missing"], "incomplete answer")
        sources = []
        attachments = {}
        info = json.loads(row["meta"])
        for press in range(1, info["step"] + 1):
            capture = api.load(ledger.path / f"{info['case']}-{press}.json")
            require(
                digest(capture) == info.get("history", [info["inputHash"]])[press - 1],
                "capture changed",
            )
            for source in capture["sources"]:
                attachments[source["id"]] = source.pop("image")
                if source.get("desktop"):
                    source["desktop"].pop("ax", None)
                sources.append(source)
        (images / (shared.encode().hex() + ".json")).write_text(
            encode({shared: attachments})
        )
        answers.append(
            dict(
                id=uid,
                problem=shared,
                question=shared,
                thread="replay-" + shared,
                parent=None,
                previous=shared if answers else None,
                level=0,
                sources=sources,
                status="complete",
                read=True,
                archived=False,
                generation=info["step"],
                base=None,
                base_complete=True,
                steps=formatted["steps"],
                text=formatted["text"],
                missing=[],
                example_check="unknown",
            )
        )
    library = dict(
        answers=answers,
        deleted=[],
        repeats=[],
        selected=receipt,
        seq=100 * len(entries),
    )
    (state / "problems.json").write_text(encode(dict(reader=dict(library=library))))
    return dict(
        live=0,
        selected=receipt,
        steps=[
            dict(
                id=r["id"],
                previous=r["previous"],
                sources=len(r["sources"]),
                sha=digest(r["text"]),
            )
            for r in answers
        ],
    )


def review(
    api: ModuleType,
    ledger: Ledger,
    plan: dict,
    receipt: str,
    folder: Path,
    partner: str | None = None,
    config: dict | None = None,
) -> dict:
    import base64

    with ledger.transaction() as db:
        target = db.execute(
            "SELECT meta,sub FROM calls WHERE receipt=? AND state='complete'",
            (receipt,),
        ).fetchone()
        require(target, "unknown completed revision")
        meta = json.loads(target["meta"])
        if partner and config:
            require(
                meta["step"] == 1
                and meta["case"] in config["cases"]
                and ("variants" in config or target["sub"] == "claude"),
                "unexpected comparison",
            )
            first = partner
        else:
            require(
                meta["step"] == 2 and meta["case"] == "workers", "need Workers revision"
            )
            first = db.execute(
                "SELECT receipt FROM calls WHERE key=?",
                (meta["parent"]["answer"]["key"],),
            ).fetchone()[0]
    phase = (
        (config.get("phase", "teaching") if "variants" in config else "routine")
        if config
        else "exploration"
    )
    rubric = "algorithm-visual" if config and meta["case"] != "workers" else "visual"
    sub = "codex" if target["sub"] == "claude" else "claude"
    model = "gpt-6.2-sol" if sub == "codex" else "claude-sonnet-5-5"
    text = (api.REGISTRY / (rubric + "-v1.txt")).read_text()
    stage = dict(
        id="visual",
        model=model,
        parameters=dict(effort="low"),
        subscription=sub,
        prompt=rubric + "@1.0.0",
        revision=digest(text),
    )
    sources = []
    for uid in (first, receipt):
        for name in ("answer.png", "review-answer-fullscreen.png"):
            data = (folder / uid / name).read_bytes()
            require(data.startswith(b"\x89PNG\r\n\x1a\n"), "expected PNG evidence")
            sources.append(
                dict(
                    id=uid + name,
                    kind="image",
                    text=name,
                    at=0,
                    image="data:image/png;base64," + base64.b64encode(data).decode(),
                )
            )
    hashes = [digest(s) for s in sources]
    key = fingerprint(stage, hashes, meta["parent"], 1, meta["runtime"])
    root = ledger.path
    binary = api.build()
    settings = access()
    require("low" in settings["models"].get(model, []), "judge unavailable")
    slot = ledger.admit(
        phase,
        key,
        stage,
        config["budget"] if config else plan["budget"],
        plan["reserve"],
        quota(ledger, sub),
        api.MODELS[model]["tokens"],
        dict(
            case=meta["case"],
            judges=[first, receipt],
            control=partner if phase == "investigation" else None,
            hashes=hashes,
            revision=api.manifest(api.REGISTRY / "screen.json")["revision"],
        ),
    )
    if slot["status"] == "admitted":
        call = dict(
            admission=key,
            model=model,
            effort="low",
            replay=str(root),
            template=text,
            upstream="",
            recorded=[],
        )
        result: dict
        try:
            result = api.invoke(
                binary,
                dict(
                    stage=call,
                    capture=dict(id="review", sources=sources),
                    end_to_end=False,
                ),
                root,
            )
        except (
            OSError,
            ValueError,
            TypeError,
            KeyError,
            subprocess.SubprocessError,
        ) as err:
            result = dict(status="failed", verdict="error", error=type(err).__name__)
        ledger.finish(key, result)
    elif not slot.get("reused"):
        return dict(status=slot["status"])
    return dict(status="recorded", key=key, usage=ledger.summary(phase))
