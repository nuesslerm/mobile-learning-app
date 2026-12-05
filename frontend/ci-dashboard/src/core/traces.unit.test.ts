import { describe, expect, it } from "vitest";
import { lcpTrend, screenTimings, slowestCalls, type Trace } from "./traces";

const trace = (sha: string, day: number, name: string, screen: string, p50Ms: number, p95Ms = p50Ms, calls = 3): Trace => ({
  sha, recordedAt: `2026-12-0${day}T10:00:00.000Z`, profile: "local", suite: "app-session", name, screen, calls, p50Ms, p95Ms, maxMs: p95Ms,
});

const traces = [
  trace("old", 1, "ui.fcp", "leetcode/library", 12), trace("old", 1, "ui.lcp", "leetcode/library", 80, 120),
  trace("new", 2, "ui.fcp", "leetcode/library", 10), trace("new", 2, "ui.lcp", "leetcode/library", 60, 90, 6),
  trace("new", 2, "ui.lcp", "leetcode/_layout", 5), trace("new", 2, "ui.lcp", "tamil-writing/index", 30),
  trace("new", 2, "http.client GET /v1/tasks/{id}", "", 30, 70, 9), trace("new", 2, "db.plan_store.getItem", "", 1, 3, 30),
  trace("old", 1, "db.plan_store.getItem", "", 1, 9, 30),
];

describe("dashboard traces", () => {
  it("Given two commits of one screen, when the timings are read, then the latest FCP and LCP show with the LCP gain against the commit before", () => {
    expect(screenTimings(traces).find((row) => row.screen === "leetcode/library")).toEqual({
      screen: "leetcode/library", sha: "new", fcpP50Ms: 10, lcpP50Ms: 60, lcpP95Ms: 90, calls: 6, lcpDeltaMs: -20,
    });
  });

  it("Given a screen measured once, when the timings are read, then it has no delta, and a layout root is not listed as a screen", () => {
    const rows = screenTimings(traces);
    expect(rows.map((row) => row.screen)).toEqual(["leetcode/library", "tamil-writing/index"]);
    expect(rows[1]!.lcpDeltaMs).toBeNull();
  });

  it("Given a screen over time, when its trend is read, then the points run oldest first", () => {
    expect(lcpTrend(traces, "leetcode/library").map(([, ms]) => ms)).toEqual([80, 60]);
  });

  it("Given http and data calls, when the slowest are read, then only the latest commit counts, slowest p95 first", () => {
    expect(slowestCalls(traces).map((c) => [c.name, c.p95Ms])).toEqual([["http.client GET /v1/tasks/{id}", 70], ["db.plan_store.getItem", 3]]);
  });

  it("Given no traces, when read, then every view is empty", () => {
    expect([screenTimings([]), lcpTrend([], "x"), slowestCalls([])]).toEqual([[], [], []]);
  });
});
