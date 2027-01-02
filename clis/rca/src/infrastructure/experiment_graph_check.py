"""Recorded controls exercise the same stage dispatcher without subscription access."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import ModuleType
from threading import Event, Lock, Barrier

from experiment_campaign import register
from experiment_trial import perform, save, Stream
from libraries.evaluation.python.ledger import Ledger
from libraries.evaluation.python.plan import digest, require

CODE = """## Question
- Follow aliases
- Reject a loop
## Code
~~~python
def resolve(links, name):
  seen = set()
  while name in links:
    if name in seen:
      return None
    seen.add(name)
    name = links[name]
  return name
~~~
## Walkthrough
Check for repeats before moving.
"""
WHY = """## Answer
Follow each link once. A repeated name means a loop.
## Example
A → B → A returns None.
## Takeaway
Remember every name visited.
## Cost
O(n) time and space for n visited names.
"""


def check(api: ModuleType, inputs: Path, home: Path) -> dict:
    require(not home.exists(), "choose a new control directory")
    plan = register(api, inputs)
    ledger = Ledger(home)
    binary = api.build()
    capture = api.load(inputs / "aliases-1.json")
    stages = plan["candidates"]["C"]["stages"]
    fixture = dict(
        solution={"chunks": CODE.splitlines(True)},
        explanation={"chunks": WHY.splitlines(True)},
    )
    single = dict(answer={"chunks": (CODE + WHY).splitlines(True)})
    out = {}
    queues = {"claude": Lock(), "codex": Lock()}
    submitted = Event()
    pending = []

    def trial(
        label: str,
        jobs: list,
        playback: dict,
        order: str | None = None,
        prior: str | None = None,
        follow: bool = False,
    ) -> dict:
        request = api.load(inputs / "aliases-1.json")
        history = [digest(capture)]
        if prior:
            extra = api.load(inputs / "aliases-1.json")
            extra["sources"][0]["desktop"]["ax"]["blocks"].append(
                dict(
                    role="AXStaticText",
                    text="Correction: trace a continuing chain too.",
                )
            )
            request["sources"].extend(extra["sources"])
            history.append(digest(extra))
        status = Event()
        both = Barrier(2)

        def gate(name: str, event: dict, stream: Stream, when: str) -> None:
            if label == "follow-up" and event["event"] == "queued":
                submitted.set()
            if order and event["event"] == "receipt":
                both.wait(15)
            if not order or event["event"] != "parsed":
                return
            if name != order and when == "before":
                require(status.wait(15), "first stage stalled")
            elif name == order and when == "after" and stream.useful:
                if follow and not status.is_set():
                    partial = stream.text()
                    require(
                        "## Code" in partial and "## Answer" not in partial,
                        "wrong previous answer",
                    )
                    pending.append(
                        pool.submit(
                            trial,
                            "follow-up",
                            plan["candidates"]["A"]["stages"],
                            single,
                            prior=partial,
                        )
                    )
                    require(submitted.wait(15), "revision was not queued")
                status.set()

        spec = dict(
            label=label,
            case="aliases",
            phase="exploration",
            cap=60,
            host=plan["digest"],
            benchmark=dict(
                id="control", name="Recorded stage controls", revision=plan["digest"]
            ),
            stages=jobs,
            pipeline="Combined"
            if len(jobs) == 1
            else "Parallel"
            if not any(j["depends"] for j in jobs)
            else "Dependent",
            repetition=1 if label == "reuse" else 1 + len(out),
        )
        result = perform(
            api,
            binary,
            ledger,
            spec,
            request,
            history,
            fixture=playback,
            observe=gate,
            queues=queues,
            prior=prior,
        )
        save(home, result)
        out[label] = dict(
            id=result["id"],
            stages=[s["state"] for s in result["stages"]],
            reused=result["reused"],
            queue=[s["queueMs"] for s in result["stages"]],
            attempts=sum(s["attempts"] for s in result["stages"]),
            first=result["first"],
            code=result["codeAvailableMs"],
            explanation=result["explanationAvailableMs"],
            complete=result["completionMs"],
            missing=result["checked"]["missing"],
        )
        return result

    with ThreadPoolExecutor(max_workers=1) as pool:
        first = trial("code-first", stages, fixture, "solution", follow=True)
        follow = pending[0].result()
    require(
        follow["stages"][0]["state"] == "complete" and not follow["checked"]["missing"],
        "queued follow-up did not finish",
    )
    require(
        "## Code" in first["raw"]
        and len(follow["history"]) == 2
        and follow["id"] != first["id"],
        "follow-up replaced parent",
    )
    require(submitted.is_set(), "follow-up missed the first submission")
    require(
        not first["checked"]["missing"]
        and first["codeAvailableMs"] <= first["explanationAvailableMs"],
        "code stream",
    )
    require("follow-up" in out, "revision did not arrive during stall")
    require(
        max(s["startMs"] for s in first["stages"])
        < min(s["endMs"] for s in first["stages"]),
        "missing overlap",
    )
    second = trial("explanation-first", stages, fixture, "explanation")
    require(
        first["raw"] == second["raw"]
        and second["explanationAvailableMs"] <= second["codeAvailableMs"],
        "explanation stream",
    )
    cached = trial("reuse", stages, fixture)
    require(
        cached["reused"]
        and cached["completionMs"] is None
        and cached["raw"] == first["raw"],
        "cache attributed to fresh call",
    )
    chain = [
        stages[0],
        dict(stages[1], depends=["solution"], inputs=["$capture", "solution"]),
    ]
    chain.append(
        dict(
            stages[1],
            id="repair",
            depends=["explanation"],
            inputs=["explanation"],
            when=dict(stage="explanation", result="fail"),
        )
    )
    result = trial("dependencies", chain, fixture)
    a, b, c = result["stages"]
    require(
        c["state"] == "skipped" and a["endMs"] <= b["startMs"], "dependent dispatch"
    )
    sent = api.load(home / (b["receipt"] + ".json"))
    require("seen.add(name)" in sent["parts"][0]["text"], "upstream absent")
    broken = trial(
        "blocked", chain, dict(fixture, solution=dict(chunks=[], failure=True))
    )
    require(
        [s["state"] for s in broken["stages"]] == ["failed", "blocked", "blocked"],
        "failure did not block",
    )
    return dict(live=0, controls=out)
