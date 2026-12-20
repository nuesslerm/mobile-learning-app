import { describe, expect, it } from "vitest";
import {
  budgetBadge, budgetDelta, budgetLimitLabel, budgetScale, cpuCells, formatValue, groupBudgets, hasPreviousRun, parseRunners, parseRunnersIndex,
  phaseTotals, pickRunner, runnerSplit, sampleLevel, sampleSeries, spanBars, timeTicks, waterfall,
  type Budget, type Step,
} from "./runners";

const thresholds = { idleCpuPct: 25, saturatedCpuPct: 90, saturatedPsiPct: 20, sampleS: 5 };
const step = (no: number, phase: Step["phase"], startedAt: number, endedAt: number): Step => ({
  no, name: `step ${no}`, phase, startedAt, endedAt, conclusion: "success", idleS: null, saturatedS: null, iowaitAvg: null,
});
const budget = (over: Partial<Budget>): Budget => ({
  key: "wall", label: "Wall time", description: "", unit: "s", value: 100, previous: 80, limit: 120, better: "lower", verdict: "within", ...over,
});

const doc = {
  ok: true, schema: "ci-runners/1", generatedAt: 9,
  run: { runId: "7", sha: "a".repeat(40), title: "Fix", startedAt: 1000, endedAt: 1400, wallS: 400, conclusion: "success",
    runnerS: 500, setupS: 100, testS: 380, postS: 20, queueS: 10, idleS: 30, saturatedS: 40 },
  thresholds,
  budgets: [budget({}), budget({ key: "queue", verdict: "over", value: 200, limit: 60 })],
  lanes: [{ lane: "rust-flow", shards: 2, targetS: 300, ceilingS: 600, slowestJob: "rust-flow 2/2", slowestS: 300, previousSlowestS: null,
    runnerS: 500, setupS: 100, testS: 380, idleS: 30, saturatedS: 40, cpuAvg: 70, memPeakMb: 3000 }],
  runners: [
    { job: "setup", lane: "setup", shard: null, of: null, runner: "GitHub Actions 1", conclusion: "success", queuedS: 0, startedAt: 1000, endedAt: 1100, secs: 100,
      steps: [step(1, "setup", 1000, 1100)], units: [], tasks: [], samples: null },
    { job: "rust-flow 2/2", lane: "rust-flow", shard: 2, of: 2, runner: "GitHub Actions 3", conclusion: "success", queuedS: 10, startedAt: 1110, endedAt: 1400, secs: 290,
      steps: [step(0, "queue", 1100, 1110), step(1, "setup", 1110, 1160), step(8, "tests", 1160, 1390), step(19, "post", 1390, 1400)],
      units: [{ unit: "crate/b", startedMs: 1_200_000, endedMs: 1_300_000, ms: 100_000, outcome: "ran" }, { unit: "crate/a", startedMs: 1_160_000, endedMs: 1_170_000, ms: 10_000, outcome: "hit" }],
      tasks: [], samples: { t0: 1160, t: [0, 5, 10], cpu: [10, 50, 95], memMb: [1, 2, 3], iowait: [0, 1, null], load1: [1, 2, 3], psiCpu: [0, 0, 0], psiMem: [0, 0, 0], psiIo: [0, 0, 0], procs: [1, 1, 1] } },
    { job: "rust-flow 1/2", lane: "rust-flow", shard: 1, of: 2, runner: "GitHub Actions 2", conclusion: "success", queuedS: 0, startedAt: 1100, endedAt: 1300, secs: 200,
      steps: [step(8, "tests", 1100, 1300)], units: [], tasks: [], samples: null },
  ],
};

describe("runner report", () => {
  it("Given a ci-runners-index/1 document, when parsed, then each run keeps its budget counts newest first", () => {
    const index = parseRunnersIndex({ ok: true, schema: "ci-runners-index/1", generatedAt: 5, runs: [
      { runId: "2", sha: "b", title: "New", startedAt: 20, endedAt: null, wallS: null, conclusion: null, runners: 3, runnerS: 90, budgetsOver: 1, budgetsTotal: 7 },
      { runId: "1", sha: "a", title: "Old", startedAt: 10, endedAt: 15, wallS: 5, conclusion: "success", runners: 2, runnerS: 9, budgetsOver: 0, budgetsTotal: 7 },
    ] });
    expect(index.runs.map((r) => [r.runId, r.budgetsOver, r.budgetsTotal, r.wallS])).toEqual([["2", 1, 7, null], ["1", 0, 7, 5]]);
  });

  it("Given documents of another schema, when parsed, then both parsers refuse them", () => {
    expect(() => parseRunnersIndex({ ok: true, schema: "ci-runners-index/2", runs: [] })).toThrow();
    expect(() => parseRunners({ ...doc, schema: "ci-runners/2" })).toThrow("ci-runners/1");
    expect(() => parseRunners({ ...doc, ok: false })).toThrow();
  });

  it("Given a runner without samples and one with a missing reading, when parsed, then the gaps stay null", () => {
    const detail = parseRunners(doc);
    expect(detail.runners[0]!.samples).toBeNull();
    expect(detail.runners[1]!.samples?.iowait).toEqual([0, 1, null]);
    expect(detail.runners[1]!.units.map((u) => u.name)).toEqual(["crate/b", "crate/a"]);
  });

  it("Given budgets over, within and unmeasured, when grouped, then the counts read N of M and the worst overshoot leads", () => {
    const groups = groupBudgets([
      budget({ key: "a", verdict: "over", value: 130, limit: 120 }),
      budget({ key: "b", verdict: "over", value: 300, limit: 120 }),
      budget({ key: "c" }),
      budget({ key: "d", value: null, verdict: "no-data" }),
      budget({ key: "e", limit: null }),
    ]);
    expect(groups.attention.map((b) => b.key)).toEqual(["b", "a"]);
    expect(groups.within.map((b) => b.key)).toEqual(["c"]);
    expect(groups.unmeasured.map((b) => b.key)).toEqual(["d", "e"]);
    expect([groups.over, groups.total]).toEqual([2, 4]);
  });

  it("Given a budget per verdict, when badged, then each reads over, within, no budget or no data", () => {
    expect([
      budgetBadge(budget({ verdict: "over" })).label, budgetBadge(budget({})).label,
      budgetBadge(budget({ limit: null })).label, budgetBadge(budget({ value: null, verdict: "no-data" })).label,
    ]).toEqual(["Over budget", "Within budget", "No budget", "No data"]);
  });

  it("Given a value, its previous run and a budget, when scaled, then all three share one track with headroom", () => {
    const scale = budgetScale(budget({ value: 100, previous: 50, limit: 125 }));
    expect(scale.limitPct).toBeCloseTo(100 / 1.08);
    expect(scale.valuePct! / scale.previousPct!).toBeCloseTo(2);
    expect(budgetScale(budget({ value: 0, previous: null, limit: 0 }))).toEqual({ previousPct: null, valuePct: 0, limitPct: 0 });
  });

  it("Given lower-is-better and higher-is-better changes, when compared with the previous run, then the arrow and tone follow the direction", () => {
    expect(budgetDelta(budget({ value: 130, previous: 100 }))).toEqual({ text: "▲ +30s", tone: "bad" });
    expect(budgetDelta(budget({ unit: "%", better: "higher", value: 70, previous: 60 }))).toEqual({ text: "▲ +10 pp", tone: "good" });
    expect(budgetDelta(budget({ value: 80, previous: 100 }))).toEqual({ text: "▼ −20s", tone: "good" });
    expect(budgetDelta(budget({ value: 100.2, previous: 100 }))?.text).toBe("= no change");
    expect(budgetDelta(budget({ previous: null }))).toBeNull();
    expect([budgetLimitLabel(budget({ limit: 900 })), budgetLimitLabel(budget({ limit: 610 })), budgetLimitLabel(budget({ unit: "%", better: "higher", limit: 60 }))])
      .toEqual(["Budget ≤ 15m", "Budget ≤ 10m 10s", "Budget ≥ 60%"]);
    expect([formatValue(6250, "MB"), formatValue(4.25, "%"), formatValue(null, "s")]).toEqual(["6,250 MB", "4.3%", "—"]);
  });

  it("Given a share that fell from 55.3% to 29.7%, when compared with the previous run, then the change reads in percentage points", () => {
    expect(budgetDelta(budget({ unit: "%", value: 29.7, previous: 55.3 }))).toEqual({ text: "▼ −26 pp", tone: "good" });
    expect(budgetDelta(budget({ unit: "%", value: 14.3, previous: 10.05 }))).toEqual({ text: "▲ +4.3 pp", tone: "bad" });
    expect(budgetDelta(budget({ unit: "%", value: 30.01, previous: 30 }))?.text).toBe("= no change");
  });

  it("Given the run index, when a run's budgets lack a previous value, then only the oldest run reads as having no run before it", () => {
    const run = (runId: string, startedAt: number) => ({ runId, sha: "", title: "", startedAt, endedAt: null, wallS: null, conclusion: null, runners: 0, runnerS: 0, budgetsOver: 0, budgetsTotal: 0 });
    const runs = [run("2", 20), run("1", 10)];
    expect([hasPreviousRun(runs, 20), hasPreviousRun(runs, 10), hasPreviousRun([], 10), hasPreviousRun(null, 10)]).toEqual([true, false, false, true]);
  });

  it("Given readings around the thresholds, when bucketed, then low is idle, high CPU or CPU pressure is saturated and a gap is none", () => {
    expect([
      sampleLevel(24, 0, thresholds), sampleLevel(25, 0, thresholds), sampleLevel(91, 0, thresholds),
      sampleLevel(60, 21, thresholds), sampleLevel(null, 0, thresholds),
    ]).toEqual(["idle", "busy", "saturated", "saturated", "none"]);
  });

  it("Given consecutive samples, when laid on the run axis, then each covers the interval before it and equal neighbours merge into one cell", () => {
    const samples = { t0: 1050, t: [0, 5, 10, 15], cpu: [10, 12, 50, 95], memMb: [], iowait: [], load1: [], psiCpu: [0, 0, 0, 0], psiMem: [], psiIo: [], procs: [] };
    expect(cpuCells(samples, thresholds, 1000, 100)).toEqual([
      { level: "idle", left: 45, width: 10 }, { level: "busy", left: 55, width: 5 }, { level: "saturated", left: 60, width: 5 },
    ]);
    expect(cpuCells(null, thresholds, 1000, 100)).toEqual([]);
  });

  it("Given a late sample and one after a long silence, when laid on the run axis, then the late one reaches back over the jitter and the silence stays a gap", () => {
    const late = { t0: 1050, t: [0, 6, 30], cpu: [10, 10, 10], memMb: [], iowait: [], load1: [], psiCpu: [0, 0, 0], psiMem: [], psiIo: [], procs: [] };
    expect(cpuCells(late, thresholds, 1000, 100)).toEqual([{ level: "idle", left: 45, width: 11 }, { level: "idle", left: 70, width: 10 }]);
  });

  it("Given a span of 400 s, when ticked, then the ticks are round minutes from zero", () => {
    expect(timeTicks(400).map((t) => t.label)).toEqual(["0s", "1m", "2m", "3m", "4m", "5m", "6m"]);
    expect(timeTicks(1312).map((t) => t.s)).toEqual([0, 180, 360, 540, 720, 900, 1080, 1260]);
    expect(timeTicks(1312)[1]!.pct).toBeCloseTo((180 * 100) / 1312);
  });

  it("Given runners of two lanes, when laid out, then each lane gets a header with its contract's target, ceiling and previous slowest shard, and its runners follow by shard", () => {
    const w = waterfall(parseRunners(doc));
    expect(w.spanS).toBe(400);
    expect(w.rows.map((r) => (r.kind === "lane" ? `# ${r.lane} ${r.runners}` : r.runner.job))).toEqual(["# setup 1", "setup", "# rust-flow 2", "rust-flow 1/2", "rust-flow 2/2"]);
    const previous = waterfall(parseRunners({ ...doc, lanes: [{ ...doc.lanes[0], previousSlowestS: 280 }] }));
    expect(previous.rows.filter((r) => r.kind === "lane").map((r) => [r.lane, r.targetS, r.ceilingS, r.previousSlowestS]))
      .toEqual([["setup", null, null, null], ["rust-flow", 300, 600, 280]]);
    const shard = w.rows[4]!;
    if (shard.kind !== "runner") throw new Error("expected a runner row");
    expect([shard.left, shard.width]).toEqual([25, 75]);
    expect(shard.segments.map((s) => [s.phase, s.left, s.width])).toEqual([["queue", 25, 2.5], ["setup", 27.5, 12.5], ["tests", 40, 57.5], ["post", 97.5, 2.5]]);
    expect(shard.cells.map((c) => c.level)).toEqual(["idle", "busy", "saturated"]);
  });

  it("Given a runner's steps, when totalled, then phases sum per kind and the split folds install into setup", () => {
    const steps = [step(0, "queue", 0, 3), step(1, "setup", 3, 13), step(2, "install", 13, 20), step(3, "tests", 20, 80), step(4, "other", 80, 82), step(5, "post", 82, 83)];
    expect(phaseTotals(steps)).toEqual({ queue: 3, setup: 10, install: 7, tests: 60, post: 1, other: 2 });
    const runner = parseRunners(doc).runners[1]!;
    expect(runnerSplit({ ...runner, steps, queuedS: 3 })).toEqual({ queueS: 3, setupS: 17, testS: 60, postS: 1, otherS: 2 });
  });

  it("Given a run that queued before its first runner, when laid out from the first job, then the queue is cut off and the axis starts at that job", () => {
    const w = waterfall(parseRunners(doc), "first-job");
    expect(w.spanS).toBe(400);
    const shard = w.rows[4]!;
    if (shard.kind !== "runner") throw new Error("expected a runner row");
    expect(shard.segments.map((s) => [s.phase, s.left, s.width])).toEqual([["queue", 25, 2.5], ["setup", 27.5, 12.5], ["tests", 40, 57.5], ["post", 97.5, 2.5]]);
    const late = waterfall(parseRunners({ ...doc, runners: [{ ...doc.runners[1], startedAt: 1200, queuedS: 100, steps: [step(0, "queue", 1100, 1200), step(1, "tests", 1200, 1400)] }] }), "first-job");
    const row = late.rows[1]!;
    if (row.kind !== "runner") throw new Error("expected a runner row");
    expect([late.spanS, row.left, row.segments.map((s) => s.phase)]).toEqual([200, 0, ["tests"]]);
  });

  it("Given no selection or an unknown job, when a runner is picked, then the slowest one is shown", () => {
    const detail = parseRunners(doc);
    expect(pickRunner(detail, null)?.job).toBe("rust-flow 2/2");
    expect(pickRunner(detail, "setup")?.job).toBe("setup");
    expect(pickRunner(detail, "gone")?.job).toBe("rust-flow 2/2");
  });

  it("Given a runner's units and samples, when drawn on its lifetime, then bars sort by start and samples count from its start", () => {
    const runner = parseRunners(doc).runners[1]!;
    const bars = spanBars({ ...runner, startedAt: 1100, endedAt: 1400 }, runner.units);
    expect(bars.map((b) => [b.name, Math.round(b.left), Math.round(b.width), b.ms])).toEqual([["crate/a", 20, 3, 10_000], ["crate/b", 33, 33, 100_000]]);
    expect(sampleSeries(runner, "cpu")).toEqual([[50, 10], [55, 50], [60, 95]]);
  });
});
