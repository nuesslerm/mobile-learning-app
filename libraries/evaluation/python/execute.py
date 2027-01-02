"""Schedule independent stages, preserving both skipped and failed outcomes."""

from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from collections.abc import Callable


def execute(stages: list, dispatch: Callable[[dict, dict], dict]) -> dict:
    todo = {s["id"]: s for s in stages}
    done, running = {}, {}
    with ThreadPoolExecutor(max_workers=4) as pool:
        while todo or running:
            for name in list(todo):
                stage = todo[name]
                if not set(stage["depends"]) <= done.keys():
                    continue
                del todo[name]
                condition = stage.get("when")
                if any(done[d]["status"] != "complete" for d in stage["depends"]):
                    done[name] = dict(status="blocked")
                elif (
                    condition
                    and done[condition["stage"]]["verdict"] != condition["result"]
                ):
                    done[name] = dict(status="skipped")
                else:
                    parents = {
                        d: done[d] for d in stage["depends"] if d in stage["inputs"]
                    }
                    running[pool.submit(dispatch, stage, parents)] = name
            if running:
                for future in wait(running, return_when=FIRST_COMPLETED).done:
                    done[running.pop(future)] = future.result()
            elif todo and not any(
                set(s["depends"]) <= done.keys() for s in todo.values()
            ):
                raise ValueError("unresolvable graph")
    return {s["id"]: done[s["id"]] for s in stages}
