import { describe, expect, it } from "vitest";
import { append, emptySeries, hasData } from "./series";
import type { Sample } from "./types";

const sample = (over: Partial<Sample>): Sample => ({ t: 0, jsFps: 60, uiFps: 0, cpu: 1, memMb: 1, commits: 0, renders: 0, renderMs: 0, top: [], ...over });

describe("series", () => {
  it("given a sample with 4 commits and 20 ms of render, when appended, then commits per second and ms per commit are charted", () => {
    const series = append(emptySeries(), [sample({ commits: 4, renderMs: 20 })]);
    expect([series.commits, series.renderMs, series.msPerCommit]).toEqual([[4], [20], [5]]);
  });

  it("given a second with no commits, when appended, then ms per commit is 0 rather than NaN", () => {
    expect(append(emptySeries(), [sample({})]).msPerCommit).toEqual([0]);
  });

  it("given only zero UI fps, when checked, then the lane has no data", () => {
    expect(hasData(append(emptySeries(), [sample({}), sample({})]).uiFps)).toBe(false);
  });
});
