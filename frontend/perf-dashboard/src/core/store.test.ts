import { waitUntil } from "@lib/waits";
import { describe, expect, it } from "vitest";
import type { PerfFeed } from "./ports";
import { createStore } from "./store";
import type { Sample, Summary, TraceEvent } from "./types";

const stat = { avg: 60, min: 60, p95: 60, max: 60, jank: 0 };
const summary: Summary = { samples: 2, jsFps: stat, uiFps: stat, cpu: stat, memMb: stat, commits: 4, renders: 4, renderMs: 2, top: [] };
const event = (t: number, name: string): TraceEvent => ({ t, durationMs: 10, name, error: false });
const sample = (t: number, events: TraceEvent[] = []): Sample => ({ t, jsFps: 60, uiFps: 60, cpu: 1, memMb: 1, commits: 1, renders: 1, renderMs: 1, top: [], events });

function feedWith(batch: Sample[]): PerfFeed {
  let served = false;
  return {
    exportUrl: "",
    summary: () => Promise.resolve(summary),
    clear: () => Promise.resolve(),
    poll: (_from, signal) => {
      if (!served) {
        served = true;
        return Promise.resolve(batch);
      }
      return new Promise<Sample[]>((_, reject) => signal.addEventListener("abort", () => reject(new Error("aborted"))));
    },
  };
}

const until = (check: () => boolean) => waitUntil("store update", { deadlineMs: 2000 }, () => check() ? true : undefined);

describe("store baseline and playback", () => {
  it("given a followed run when it is saved as the baseline then the baseline keeps that run's waterfall data after a clear", async () => {
    const store = createStore(feedWith([sample(1000, [event(900, "GET /a")]), sample(2000)]));
    const stop = store.subscribe(() => {});
    await until(() => store.snapshot().summary !== null && store.snapshot().times.length === 2);

    store.saveBaseline();
    await store.clear();

    expect(store.snapshot().baseline?.events.map((e) => e.name)).toEqual(["GET /a"]);
    expect(store.snapshot().baseline?.times).toEqual([1000, 2000]);
    expect(store.snapshot().times).toEqual([]);
    stop();
  });

  it("given a highlighted group when the same group is chosen again then the highlight clears", () => {
    const store = createStore(feedWith([]));

    store.highlight("react.commit");
    expect(store.snapshot().highlight).toBe("react.commit");
    store.highlight("react.commit");

    expect(store.snapshot().highlight).toBeNull();
  });

  it("given a recording when scrubbed past either end then the cursor stays inside the recording", async () => {
    const store = createStore(feedWith([sample(1000), sample(2000)]));
    const stop = store.subscribe(() => {});
    await until(() => store.snapshot().times.length === 2);

    store.scrub(99);
    expect(store.snapshot().cursor).toBe(1);
    store.scrub(-5);

    expect(store.snapshot().cursor).toBe(0);
    stop();
  });
});
