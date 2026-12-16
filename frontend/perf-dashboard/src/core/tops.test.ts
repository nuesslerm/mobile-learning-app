import { describe, expect, it } from "vitest";
import { placeTops } from "./tops";
import type { Sample } from "./types";

const sample = (t: number, topFrom: number, selfMs: number): Sample => ({ t, jsFps: 60, uiFps: 60, cpu: 1, memMb: 1, commits: 0, renders: 0, renderMs: 0, top: [{ name: "f", selfMs }], topFrom, events: [] });

describe("placeTops", () => {
  const times = [1000, 2000, 3000, 4000];
  const empty = times.map(() => []);

  it("given a profile that began 3 s before its sample when placed then the 3 seconds it covered share its time", () => {
    const placed = placeTops(times, empty, sample(4000, 1000, 30));
    expect(placed.map((top) => top[0]?.selfMs)).toEqual([undefined, 10, 10, 10]);
  });

  it("given a sample without a profile when placed then nothing changes", () => {
    expect(placeTops(times, empty, { ...sample(4000, 0, 0), top: [] })).toBe(empty);
  });
});
