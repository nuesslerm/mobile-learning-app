import { waitUntil } from "@lib/waits";
import { describe, expect, it } from "vitest";
import { follow } from "./follow";
import type { PerfFeed } from "./ports";
import type { Sample } from "./types";

const sample = (t: number): Sample => ({ t, jsFps: 60, uiFps: 60, cpu: 1, memMb: 1, commits: 0, renders: 0, renderMs: 0, top: [], events: [] });

function scriptedFeed(batches: Sample[][]): PerfFeed & { fromValues: number[] } {
  const fromValues: number[] = [];
  return {
    fromValues,
    exportUrl: "",
    summary: () => Promise.reject(new Error("unused")),
    clear: () => Promise.resolve(),
    poll: (from, signal) => {
      fromValues.push(from);
      const next = batches.shift();
      return next ? Promise.resolve(next) : new Promise<Sample[]>((_, reject) => signal.addEventListener("abort", () => reject(new Error("aborted"))));
    },
  };
}


describe("follow", () => {
  it("given batches from the feed when following then each arrives at once and the next poll starts after what was seen", async () => {
    const feed = scriptedFeed([[sample(1), sample(2)], [sample(3)]]);
    const seen: number[] = [];
    const follower = follow(feed, (batch) => seen.push(...batch.map((s) => s.t)), () => {});
    await waitUntil("three polls", { deadlineMs: 1000 }, () => feed.fromValues.length >= 3 ? true : undefined);
    follower.stop();
    expect(seen).toEqual([1, 2, 3]);
    expect(feed.fromValues.slice(0, 3)).toEqual([0, 2, 3]);
  });

  it("given a cleared server when restarting then polling begins again from the first sample", async () => {
    const feed = scriptedFeed([[sample(1)]]);
    const follower = follow(feed, () => {}, () => {});
    await waitUntil("second poll", { deadlineMs: 1000 }, () => feed.fromValues.length >= 2 ? true : undefined);
    follower.restart();
    await waitUntil("restart poll", { deadlineMs: 1000 }, () => feed.fromValues.length >= 3 ? true : undefined);
    follower.stop();
    expect(feed.fromValues.at(-1)).toBe(0);
  });
});
