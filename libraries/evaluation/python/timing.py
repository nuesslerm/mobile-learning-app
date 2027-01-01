"""Observations use arrival timestamps. The last event is independent of every checkpoint."""

from libraries.evaluation.python.plan import digest


def observe(events: list, seconds: list, simulated: bool = False) -> dict:
    answers, reader = "", ""
    state, activity, first = "pending", None, None
    clock, last = 0, 0
    snapshots = []
    remaining = list(seconds)

    def snapshot(at: int) -> dict:
        return dict(
            second=at,
            status=state,
            contentHash=digest(answers),
            readerHash=digest(reader) if reader else None,
            chars=len(answers),
            stalled=state == "pending" and at * 1000 - last >= 30000,
        )

    for event in events:
        clock = event.get("clock", clock) if simulated else event["ms"]
        while remaining and remaining[0] * 1000 < clock:
            snapshots.append(snapshot(remaining.pop(0)))
        kind = event["event"]
        if kind == "delta":
            if first is None and event["text"]:
                first = clock
            answers += event["text"]
            last = clock
        if kind == "correction":
            answers = event["text"]
            last = clock
        if kind == "reader":
            data = event["data"]
            reader = reader.encode()[: data["offset"]].decode() + data["text"]
        if kind in {"delta", "activity"} and activity is None:
            activity = clock
        if kind in {"failed", "cancelled", "final"}:
            state = kind
    snapshots.extend(snapshot(t) for t in remaining)
    return dict(
        checkpoints=snapshots,
        firstTextMs=first,
        firstActivityMs=activity,
        finalMs=clock if state == "final" else None,
        terminal=state,
        observedMs=clock,
    )
