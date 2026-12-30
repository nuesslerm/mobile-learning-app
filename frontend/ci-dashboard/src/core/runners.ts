import { seconds, WALL_PHASES, type WallPhaseId } from "./contracts";

export type Phase = "queue" | "setup" | "install" | "tests" | "post" | "other";
export type Verdict = "within" | "over" | "no-data";
export type BudgetUnit = "s" | "%" | "MB";
export type Level = "idle" | "busy" | "saturated" | "none";

export type RunSummary = {
  runId: string;
  sha: string;
  title: string;
  startedAt: number;
  endedAt: number | null;
  wallS: number | null;
  conclusion: string | null;
  runners: number;
  runnerS: number;
  budgetsOver: number;
  budgetsTotal: number;
};

export type RunnersIndex = { generatedAt: number; runs: RunSummary[] };

export type RunTotals = {
  runId: string;
  sha: string;
  title: string;
  startedAt: number;
  endedAt: number | null;
  wallS: number | null;
  conclusion: string | null;
  runnerS: number;
  setupS: number;
  testS: number;
  postS: number;
  queueS: number;
  idleS: number;
  saturatedS: number;
};

export type Thresholds = { idleCpuPct: number; saturatedCpuPct: number; saturatedPsiPct: number; sampleS: number };

export type Budget = {
  key: string;
  label: string;
  description: string;
  unit: BudgetUnit;
  value: number | null;
  previous: number | null;
  limit: number | null;
  better: "lower" | "higher";
  verdict: Verdict;
};

export type GroupStat = {
  group: string;
  shards: number;
  targetS: number;
  ceilingS: number;
  slowestJob: string;
  slowestS: number;
  previousSlowestS: number | null;
  runnerS: number;
  setupS: number;
  testS: number;
  idleS: number;
  saturatedS: number;
  cpuAvg: number | null;
  memPeakMb: number | null;
};

export type Step = {
  no: number;
  name: string;
  phase: Phase;
  startedAt: number;
  endedAt: number;
  conclusion: string | null;
  idleS: number | null;
  saturatedS: number | null;
  iowaitAvg: number | null;
};

export type Span = { name: string; startedMs: number; endedMs: number | null; ms: number | null; outcome: string; cpuS?: number | null };

export type Samples = {
  t0: number;
  t: number[];
  cpu: (number | null)[];
  memMb: (number | null)[];
  iowait: (number | null)[];
  load1: (number | null)[];
  psiCpu: (number | null)[];
  psiMem: (number | null)[];
  psiIo: (number | null)[];
  procs: (number | null)[];
};

export type Runner = {
  job: string;
  group: string;
  shard: number | null;
  of: number | null;
  runner: string;
  conclusion: string | null;
  queuedS: number | null;
  startedAt: number;
  endedAt: number;
  secs: number;
  cores: number | null;
  cpuAvg: number | null;
  cpuP95: number | null;
  iowaitAvg: number | null;
  memPeakMb: number | null;
  memTotalMb: number | null;
  swapPeakMb: number | null;
  load1Max: number | null;
  psiCpuMax: number | null;
  idleS: number | null;
  saturatedS: number | null;
  readMb: number | null;
  writeMb: number | null;
  steps: Step[];
  units: Span[];
  tasks: Span[];
  samples: Samples | null;
};

export type RunnersDetail = {
  generatedAt: number;
  run: RunTotals;
  thresholds: Thresholds;
  budgets: Budget[];
  groups: GroupStat[];
  runners: Runner[];
};

const PHASE_IDS: Phase[] = ["queue", "setup", "install", "tests", "post", "other"];
const PHASE_PALETTE: Record<Phase, { label: string; wall: WallPhaseId }> = {
  queue: { label: "Queue", wall: "queueHandoverS" },
  setup: { label: "Setup", wall: "setupJobS" },
  install: { label: "Install", wall: "installDepsS" },
  tests: { label: "Tests", wall: "buildTestsS" },
  post: { label: "Post", wall: "otherShortS" },
  other: { label: "Other", wall: "cacheS" },
};

/** The runner phases in the WALL_PHASES palette of the Runs page, so a colour means the same on both. */
export const PHASES = PHASE_IDS.map((id) => ({
  id,
  label: PHASE_PALETTE[id].label,
  color: WALL_PHASES.find((p) => p.id === PHASE_PALETTE[id].wall)?.color ?? "#8c96ab",
}));

export const phaseColor = (phase: Phase) => PHASES.find((p) => p.id === phase)?.color ?? "#8c96ab";

type Raw = Record<string, unknown>;
const record = (v: unknown): Raw => (v && typeof v === "object" && !Array.isArray(v) ? v as Raw : {});
const list = (v: unknown): Raw[] => (Array.isArray(v) ? v.map(record) : []);
const num = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? v : null);
const str = (v: unknown): string | null => (typeof v === "string" ? v : null);
const numbers = (v: unknown): (number | null)[] => (Array.isArray(v) ? v.map(num) : []);
const oneOf = <T extends string>(v: unknown, options: readonly T[], fallback: T): T => (options.includes(v as T) ? v as T : fallback);

function parseRunSummary(r: Raw): RunSummary {
  return {
    runId: String(r.runId ?? ""), sha: String(r.sha ?? ""), title: String(r.title ?? ""), startedAt: num(r.startedAt) ?? 0,
    endedAt: num(r.endedAt), wallS: num(r.wallS), conclusion: str(r.conclusion), runners: num(r.runners) ?? 0, runnerS: num(r.runnerS) ?? 0,
    budgetsOver: num(r.budgetsOver) ?? 0, budgetsTotal: num(r.budgetsTotal) ?? 0,
  };
}

export function parseRunnersIndex(raw: unknown): RunnersIndex {
  const doc = record(raw);
  if (doc.ok !== true || doc.schema !== "ci-runners-index/1" || !Array.isArray(doc.runs)) throw new Error("ci/runners/index.json is not a ci-runners-index/1 document");
  return { generatedAt: num(doc.generatedAt) ?? 0, runs: list(doc.runs).map(parseRunSummary) };
}

function parseSpan(r: Raw, name: string): Span {
  return {
    name: String(r[name] ?? ""), startedMs: num(r.startedMs) ?? 0, endedMs: num(r.endedMs), ms: num(r.ms),
    outcome: String(r.outcome ?? "ran"), cpuS: num(r.cpuS),
  };
}

function parseSamples(v: unknown): Samples | null {
  const s = record(v);
  if (!Array.isArray(s.t) || num(s.t0) == null) return null;
  return {
    t0: num(s.t0) ?? 0, t: numbers(s.t).map((t) => t ?? 0), cpu: numbers(s.cpu), memMb: numbers(s.memMb), iowait: numbers(s.iowait),
    load1: numbers(s.load1), psiCpu: numbers(s.psiCpu), psiMem: numbers(s.psiMem), psiIo: numbers(s.psiIo), procs: numbers(s.procs),
  };
}

function parseRunner(r: Raw): Runner {
  const startedAt = num(r.startedAt) ?? 0;
  return {
    job: String(r.job ?? ""), group: String(r.group ?? ""), shard: num(r.shard), of: num(r.of), runner: String(r.runner ?? ""),
    conclusion: str(r.conclusion), queuedS: num(r.queuedS), startedAt, endedAt: num(r.endedAt) ?? startedAt + (num(r.secs) ?? 0),
    secs: num(r.secs) ?? 0, cores: num(r.cores), cpuAvg: num(r.cpuAvg), cpuP95: num(r.cpuP95), iowaitAvg: num(r.iowaitAvg),
    memPeakMb: num(r.memPeakMb), memTotalMb: num(r.memTotalMb), swapPeakMb: num(r.swapPeakMb), load1Max: num(r.load1Max),
    psiCpuMax: num(r.psiCpuMax), idleS: num(r.idleS), saturatedS: num(r.saturatedS), readMb: num(r.readMb), writeMb: num(r.writeMb),
    steps: list(r.steps).map((s): Step => ({
      no: num(s.no) ?? 0, name: String(s.name ?? ""), phase: oneOf(s.phase, PHASE_IDS, "other"), startedAt: num(s.startedAt) ?? startedAt,
      endedAt: num(s.endedAt) ?? num(s.startedAt) ?? startedAt, conclusion: str(s.conclusion), idleS: num(s.idleS), saturatedS: num(s.saturatedS),
      iowaitAvg: num(s.iowaitAvg),
    })),
    units: list(r.units).map((u) => parseSpan(u, "unit")),
    tasks: list(r.tasks).map((t) => parseSpan(t, "task")),
    samples: parseSamples(r.samples),
  };
}

export function parseRunners(raw: unknown): RunnersDetail {
  const doc = record(raw);
  if (doc.ok !== true || doc.schema !== "ci-runners/2" || !Array.isArray(doc.runners)) throw new Error("the runner file is not a ci-runners/2 document");
  const run = record(doc.run);
  const t = record(doc.thresholds);
  const total = (key: string) => num(run[key]) ?? 0;
  return {
    generatedAt: num(doc.generatedAt) ?? 0,
    run: {
      runId: String(run.runId ?? ""), sha: String(run.sha ?? ""), title: String(run.title ?? ""), startedAt: total("startedAt"),
      endedAt: num(run.endedAt), wallS: num(run.wallS), conclusion: str(run.conclusion), runnerS: total("runnerS"), setupS: total("setupS"),
      testS: total("testS"), postS: total("postS"), queueS: total("queueS"), idleS: total("idleS"), saturatedS: total("saturatedS"),
    },
    thresholds: {
      idleCpuPct: num(t.idleCpuPct) ?? 25, saturatedCpuPct: num(t.saturatedCpuPct) ?? 90, saturatedPsiPct: num(t.saturatedPsiPct) ?? 20,
      sampleS: num(t.sampleS) ?? 5,
    },
    budgets: list(doc.budgets).map((b): Budget => ({
      key: String(b.key ?? ""), label: String(b.label ?? b.key ?? ""), description: String(b.description ?? ""),
      unit: oneOf(b.unit, ["s", "%", "MB"] as const, "s"), value: num(b.value), previous: num(b.previous), limit: num(b.limit),
      better: b.better === "higher" ? "higher" : "lower", verdict: oneOf(b.verdict, ["within", "over", "no-data"] as const, "no-data"),
    })),
    groups: list(doc.groups).map((l): GroupStat => ({
      group: String(l.group ?? ""), shards: num(l.shards) ?? 1, targetS: num(l.targetS) ?? 300, ceilingS: num(l.ceilingS) ?? 300,
      slowestJob: String(l.slowestJob ?? ""), slowestS: num(l.slowestS) ?? 0, previousSlowestS: num(l.previousSlowestS),
      runnerS: num(l.runnerS) ?? 0, setupS: num(l.setupS) ?? 0, testS: num(l.testS) ?? 0, idleS: num(l.idleS) ?? 0,
      saturatedS: num(l.saturatedS) ?? 0, cpuAvg: num(l.cpuAvg), memPeakMb: num(l.memPeakMb),
    })),
    runners: list(doc.runners).map(parseRunner),
  };
}

export function formatValue(value: number | null, unit: BudgetUnit): string {
  if (value == null) return "—";
  if (unit === "s") return seconds(value).replace(/(\d)m 0s$/, "$1m");
  if (unit === "%") return `${Math.abs(value) < 10 ? value.toFixed(1) : Math.round(value)}%`;
  return `${Math.round(value).toLocaleString("en")} MB`;
}

export type BudgetGroups = { attention: Budget[]; within: Budget[]; unmeasured: Budget[]; over: number; total: number };

export function groupBudgets(budgets: Budget[]): BudgetGroups {
  const overshoot = (b: Budget) => (b.value == null || !b.limit ? 0 : Math.abs(b.value - b.limit) / b.limit);
  const measured = (b: Budget) => b.limit != null && b.value != null && b.verdict !== "no-data";
  const attention = budgets.filter((b) => measured(b) && b.verdict === "over").sort((a, b) => overshoot(b) - overshoot(a));
  return {
    attention,
    within: budgets.filter((b) => measured(b) && b.verdict === "within"),
    unmeasured: budgets.filter((b) => !measured(b)),
    over: attention.length,
    total: budgets.filter((b) => b.limit != null).length,
  };
}

export type Badge = { tone: "over" | "within" | "none"; label: string };

export function budgetBadge(b: Budget): Badge {
  if (b.limit == null) return { tone: "none", label: "No budget" };
  if (b.value == null || b.verdict === "no-data") return { tone: "none", label: "No data" };
  return b.verdict === "over" ? { tone: "over", label: "Over budget" } : { tone: "within", label: "Within budget" };
}

export function budgetScale(b: Budget): { previousPct: number | null; valuePct: number | null; limitPct: number | null } {
  const max = Math.max(b.value ?? 0, b.previous ?? 0, b.limit ?? 0) * 1.08 || 1;
  const pct = (v: number | null) => (v == null ? null : Math.max(0, Math.min(100, (v / max) * 100)));
  return { previousPct: pct(b.previous), valuePct: pct(b.value), limitPct: pct(b.limit) };
}

export type Delta = { text: string; tone: "good" | "bad" | "same" };

// a change of a share is in percentage points: 30% after 55% is 26 pp less, not 26% less
const formatChange = (value: number, unit: BudgetUnit) => (unit === "%" ? formatValue(value, unit).replace(/%$/, " pp") : formatValue(value, unit));

export function budgetDelta(b: Budget): Delta | null {
  if (b.value == null || b.previous == null) return null;
  const diff = b.value - b.previous;
  const shown = formatChange(Math.abs(diff), b.unit);
  if (shown === formatChange(0, b.unit)) return { text: "= no change", tone: "same" };
  const better = b.better === "lower" ? diff < 0 : diff > 0;
  return { text: diff > 0 ? `▲ +${shown}` : `▼ −${shown}`, tone: better ? "good" : "bad" };
}

/** Whether the index holds a run older than this one, so a missing previous value means "not measured" rather than "no run". */
export function hasPreviousRun(runs: RunSummary[] | null, startedAt: number): boolean {
  return runs == null || runs.some((r) => r.startedAt < startedAt);
}

export function budgetLimitLabel(b: Budget): string {
  if (b.limit == null) return "No budget";
  return `Budget ${b.better === "lower" ? "≤" : "≥"} ${formatValue(b.limit, b.unit)}`;
}

export function sampleLevel(cpu: number | null, psiCpu: number | null, t: Thresholds): Level {
  if (cpu == null) return "none";
  if (cpu > t.saturatedCpuPct || (psiCpu ?? 0) > t.saturatedPsiPct) return "saturated";
  return cpu < t.idleCpuPct ? "idle" : "busy";
}

export type Cell = { level: Level; left: number; width: number };

export function cpuCells(samples: Samples | null, t: Thresholds, origin: number, spanS: number): Cell[] {
  if (!samples || spanS <= 0) return [];
  const cells: Cell[] = [];
  samples.t.forEach((offset, i) => {
    const level = sampleLevel(samples.cpu[i] ?? null, samples.psiCpu[i] ?? null, t);
    const to = samples.t0 + offset - origin;
    const previous = samples.t[i - 1];
    // a sample averages the interval before it; a late one reaches back over the jitter, a longer silence stays a gap
    const from = to - (previous == null ? t.sampleS : Math.min(2 * t.sampleS, offset - previous));
    const left = (from * 100) / spanS;
    const width = ((to - from) * 100) / spanS;
    const last = cells.at(-1);
    if (last && last.level === level && Math.abs(last.left + last.width - left) < 1e-6) last.width += width;
    else cells.push({ level, left, width });
  });
  return cells;
}

export function phaseTotals(steps: Step[]): Record<Phase, number> {
  const totals = Object.fromEntries(PHASE_IDS.map((p) => [p, 0])) as Record<Phase, number>;
  for (const s of steps) totals[s.phase] += Math.max(0, s.endedAt - s.startedAt);
  return totals;
}

/** The run's split of a runner, where setup counts install too. */
export function runnerSplit(runner: Runner): { queueS: number; setupS: number; testS: number; postS: number; otherS: number } {
  const t = phaseTotals(runner.steps);
  return { queueS: runner.queuedS ?? t.queue, setupS: t.setup + t.install, testS: t.tests, postS: t.post, otherS: t.other };
}

export type Tick = { s: number; pct: number; label: string };
const TICK_STEPS = [5, 10, 15, 30, 60, 120, 180, 300, 600, 900, 1200, 1800, 3600, 7200];

export function tickLabel(s: number): string {
  if (s < 60) return `${s}s`;
  if (s % 60 === 0) return `${s / 60}m`;
  return `${Math.floor(s / 60)}m ${s % 60}s`;
}

export function timeTicks(spanS: number, target = 8): Tick[] {
  if (spanS <= 0) return [{ s: 0, pct: 0, label: "0s" }];
  const step = TICK_STEPS.find((s) => spanS / s <= target) ?? TICK_STEPS.at(-1)!;
  const ticks: Tick[] = [];
  for (let s = 0; s <= spanS; s += step) ticks.push({ s, pct: (s * 100) / spanS, label: tickLabel(s) });
  return ticks;
}

export type Segment = { phase: Phase; name: string; left: number; width: number; secs: number };
export type WaterfallRow =
  | { kind: "group"; group: string; runners: number; slowestS: number; targetS: number | null; ceilingS: number | null; previousSlowestS: number | null }
  | { kind: "runner"; runner: Runner; left: number; width: number; segments: Segment[]; cells: Cell[] };
export type Waterfall = { spanS: number; ticks: Tick[]; rows: WaterfallRow[] };

export type AxisStart = "run" | "first-job";

const clip = <T extends { left: number; width: number }>(items: T[]): T[] =>
  items.filter((i) => i.left + i.width > 0).map((i) => (i.left < 0 ? { ...i, left: 0, width: i.width + i.left } : i));

/** One header row per group in order of its first start, then its runners by shard; `first-job` drops the wait before the first runner started. */
export function waterfall(detail: RunnersDetail, from: AxisStart = "run"): Waterfall {
  const origin = from === "run" || !detail.runners.length ? detail.run.startedAt : Math.min(...detail.runners.map((r) => r.startedAt));
  const ends = detail.runners.map((r) => r.endedAt);
  const wall = from === "run" ? detail.run.wallS ?? 0 : 0;
  const spanS = Math.max(wall, ...ends.map((e) => e - origin), 1);
  const pct = (at: number) => ((at - origin) * 100) / spanS;
  const groups = new Map<string, Runner[]>();
  const firstStart = (r: Runner) => r.startedAt - (r.queuedS ?? 0);
  for (const r of [...detail.runners].sort((a, b) => firstStart(a) - firstStart(b))) groups.set(r.group, [...(groups.get(r.group) ?? []), r]);
  const rows: WaterfallRow[] = [];
  for (const [group, runners] of groups) {
    const stat = detail.groups.find((l) => l.group === group);
    rows.push({
      kind: "group", group, runners: runners.length, slowestS: Math.max(...runners.map((r) => r.secs)),
      targetS: stat?.targetS ?? null, ceilingS: stat?.ceilingS ?? null, previousSlowestS: stat?.previousSlowestS ?? null,
    });
    for (const runner of [...runners].sort((a, b) => (a.shard ?? 0) - (b.shard ?? 0) || a.job.localeCompare(b.job))) {
      const start = firstStart(runner);
      const steps = runner.queuedS && !runner.steps.some((s) => s.phase === "queue")
        ? [{ phase: "queue" as const, name: "Queued", startedAt: start, endedAt: runner.startedAt }, ...runner.steps]
        : runner.steps;
      const left = Math.max(0, pct(start));
      rows.push({
        kind: "runner", runner, left, width: pct(runner.endedAt) - left,
        segments: clip(steps.map((s) => ({ phase: s.phase, name: s.name, left: pct(s.startedAt), width: pct(s.endedAt) - pct(s.startedAt), secs: s.endedAt - s.startedAt }))),
        cells: clip(cpuCells(runner.samples, detail.thresholds, origin, spanS)),
      });
    }
  }
  return { spanS, ticks: timeTicks(spanS), rows };
}

export type Bar = { name: string; left: number; width: number; ms: number | null; outcome: string };

export function spanBars(runner: Runner, spans: Span[]): Bar[] {
  const from = runner.startedAt * 1000;
  const total = Math.max(1, runner.endedAt * 1000 - from);
  return [...spans].sort((a, b) => a.startedMs - b.startedMs).map((s) => {
    const end = s.endedMs ?? s.startedMs + (s.ms ?? 0);
    const left = Math.max(0, Math.min(100, ((s.startedMs - from) / total) * 100));
    return { name: s.name, left, width: Math.max(0.3, Math.min(100 - left, ((end - s.startedMs) / total) * 100)), ms: s.ms ?? end - s.startedMs, outcome: s.outcome };
  });
}

/** The selected runner, else the slowest: the one that held the run longest. */
export function pickRunner(detail: RunnersDetail, job: string | null): Runner | null {
  return detail.runners.find((r) => r.job === job) ?? [...detail.runners].sort((a, b) => b.secs - a.secs)[0] ?? null;
}

export function sampleSeries(runner: Runner, column: keyof Omit<Samples, "t0" | "t">): [number, number | null][] {
  const s = runner.samples;
  if (!s) return [];
  return s.t.map((offset, i) => [s.t0 + offset - runner.startedAt, s[column][i] ?? null]);
}

export const groupsOf = (detail: RunnersDetail): string[] => [...new Set(detail.runners.map((r) => r.group))];
