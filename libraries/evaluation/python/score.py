"""Reader scorecard. Missing checks never count as a successful observation."""

from libraries.evaluation.python.plan import require

VERSION = "reader-1.0.0"


def verdict(checks: list) -> bool | None:
    if any(v is False for v in checks):
        return False
    return True if checks and all(v is True for v in checks) else None


def judge(candidate: str, observations: list) -> bool | None:
    independent = [
        r["pass"]
        for r in observations
        if r.get("identity") and r["identity"] != candidate and r.get("evidence")
    ]
    return verdict(independent)


def score(row: dict) -> dict:
    structured = row.get("structure")
    generated = row.get("generated")
    interface = row.get("interface")
    logic = verdict(row.get("algorithm", []))
    requirements = verdict(row.get("requirements", []))
    visual = judge(row["candidate"], row.get("visual", []))
    core = [generated, structured]
    if row["kind"] == "algorithm":
        core.extend([logic, interface])
    else:
        core.append(requirements)
    if row.get("step", 1) > 1:
        core.extend([row.get("retained"), row.get("applied")])
    correct = verdict(core)
    time = row.get("completionMs")
    return dict(
        version=VERSION,
        step=row.get("step", 1),
        generated=generated,
        structure=structured,
        algorithm=logic,
        interface=interface,
        requirements=requirements,
        retained=row.get("retained"),
        applied=row.get("applied"),
        unnecessaryRevision=row.get("changed") and row.get("needed") is False
        if row.get("needed") is not None
        else None,
        regression=row.get("previous") is True and correct is False
        if row.get("previous") is not None
        else None,
        correctness=correct,
        beginner=visual,
        eligible=verdict([correct, visual]) is True,
        completedIn30=time <= 30000 if time is not None else None,
        completionMs=time,
    )


def historical(captures: dict) -> dict:
    solo, matrix, designs = captures["solo"], captures["matrix"], captures["designs"]
    results = []
    for r in solo:
        checked = r.get("standalone_checks") or r["checks"]
        compliance = verdict([c == "pass" for c in r["checks"]])
        card = score(
            dict(
                candidate=r["model"],
                kind="algorithm",
                generated=r["status"] == "done",
                structure=r["complete"],
                algorithm=[c == "pass" for c in checked],
                interface=True
                if compliance
                else False
                if r.get("standalone_checks")
                else None,
                completionMs=r["end"] if r["status"] == "done" else None,
            )
        )
        results.append(dict(id=r["key"], sha=r["output_sha"], card=card))
    by_key = {r["id"]: r["card"] for r in results}
    wrong = by_key["Rotting-mini-low"]
    require(
        wrong["algorithm"] and wrong["interface"] is False and not wrong["eligible"],
        "wrong callable counted",
    )
    slow = by_key["Flight-codex-low"]
    require(slow["correctness"] and slow["completedIn30"] is False, "slow answer lost")
    index = {r["tag"]: r for r in matrix}
    for key in ["proof-chrome-flight-image-1", "proof-chrome-coins-image-2"]:
        r = index[key]
        first = index[key[:-1] + "1"]
        changed = r["codeSha256"] != first["codeSha256"]
        repeat = (
            r["step"] > 1
            and captures["routes"][r["case"]][r["step"] - 1]["route"] == "repeat"
        )
        card = score(
            dict(
                candidate="historical",
                kind="algorithm",
                generated=r["status"] == "complete",
                structure=not r["missing"],
                algorithm=[x == "pass" for x in r["checks"]],
                step=r["step"],
                changed=changed,
                needed=None if r["step"] == 1 else not repeat,
            )
        )
        results.append(dict(id=key, card=card, sha=r["answerSha256"]))
    require(
        results[-1]["card"]["unnecessaryRevision"]
        and not results[-2]["card"]["structure"],
        "matrix evidence changed",
    )
    revision = next(
        r
        for r in designs
        if r["trial"] == "callcheck" and r["press"] == 2 and r["browser"] == "chrome"
    )
    constraints = revision["checks"]
    require(constraints["string-syntax"] is False, "lost overload expected")
    results.append(
        dict(
            id="workers-callcheck-chrome-2",
            sha=revision["sha256"],
            card=score(
                dict(
                    candidate="workers",
                    kind="design",
                    step=2,
                    generated=revision["status"] == "complete",
                    structure=not revision["missing"],
                    requirements=list(constraints.values()),
                    applied=constraints["string-syntax"],
                )
            ),
        )
    )
    visual = captures["visual"]
    require(visual["evidence"] in captures["review"], "missing independent review")
    diagram = score(dict(candidate="historical", kind="algorithm", visual=[visual]))
    require(diagram["beginner"] is False, "diagram mismatch")
    results.append(dict(id=visual["evidence"], review=visual, card=diagram))
    require(
        judge("self", [{"identity": "self", "pass": True, "evidence": "fixture"}])
        is None
        and slow["beginner"] is None
        and not slow["eligible"],
        "absent or self judgment counted",
    )
    return dict(version=VERSION, results=results, live=0)
