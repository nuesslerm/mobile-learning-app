import type { CiReportCommand, CiReportDocument, CiReportJob, CiReportRun, CiStepAggregate } from '@db/ci-store';

import { mean } from '../figures';
import { within, type TimeWindow } from '../timeWindow';

/** Under this many seconds of previous p50 a change in percent is noise: 2 s to 4 s reads +100%. */
export const LOW_SIGNAL_S = 5;
/** As the report keeps them: the newest points of a step's trend. */
export const TREND_POINTS = 50;

export type RunStatus = 'failure' | 'cancelled' | 'success' | 'other';

export interface CacheBar {
  job: string;
  tasks: number;
  hitRatePct: number;
}

export function runStamps(doc: CiReportDocument): number[] {
  return doc.runs.map((r) => r.ts).filter((t) => t > 0);
}

/** The runs of the window, newest first; a run without a stamp belongs to no window. */
export function runsIn(doc: CiReportDocument, window: TimeWindow): CiReportRun[] {
  return doc.runs.filter((r) => r.ts > 0 && within(r.ts, window)).sort((a, b) => b.ts - a.ts || b.run.run_id.localeCompare(a.run.run_id));
}

const isPlaceholder = (job: CiReportJob) => job.ts === 0;

export function runStatus(run: CiReportRun): RunStatus {
  const ran = run.jobs.filter((j) => !isPlaceholder(j));
  if (ran.some((j) => j.conclusion === 'failure')) return 'failure';
  if (ran.some((j) => j.conclusion === 'cancelled')) return 'cancelled';
  return ran.some((j) => j.conclusion === 'success') ? 'success' : 'other';
}

export function runLabel(run: CiReportRun): string {
  return `${run.run.workflow ?? 'run'} ${run.run.run_id.slice(-6)}`;
}

export interface HistoryTiles {
  runs: number;
  averageWallS: number | null;
  failed: number;
}

export function historyTiles(runs: readonly CiReportRun[]): HistoryTiles {
  return {
    runs: runs.length,
    averageWallS: mean(runs.map((r) => r.run.wall_s).filter((v): v is number => v !== null)),
    failed: runs.filter((r) => runStatus(r) === 'failure').length,
  };
}

/** Nearest rank, as the report computes it: the smallest value with at least `q` of the values at or below it. */
export function percentile(sorted: readonly number[], q: number): number | null {
  if (sorted.length === 0) return null;
  const rank = Math.ceil(q * sorted.length);
  return sorted[Math.min(Math.max(rank, 1), sorted.length) - 1] ?? null;
}

const median = (values: number[]) => percentile([...values].sort((a, b) => a - b), 0.5);

/**
 * The report's per-step aggregate (ci-store `step_aggregates`) over the given runs, newest first, so a narrowed window
 * ranks its own runs: the newer half of the stamped runs (the larger half when odd) is current, the rest previous.
 */
export function stepAggregatesOf(runs: readonly CiReportRun[]): CiStepAggregate[] {
  const stamped = runs.filter((r) => r.ts > 0);
  const current = Math.ceil(stamped.length / 2);
  const byKey = new Map<string, { job: string; step: string; samples: { index: number; secs: number }[] }>();
  stamped.forEach((run, index) => {
    const sums = new Map<string, { job: string; step: string; secs: number }>();
    for (const job of run.jobs.filter((j) => !isPlaceholder(j) && j.conclusion !== 'skipped')) {
      for (const step of job.steps) {
        if (step.durationS === null || step.conclusion === 'skipped') continue;
        const key = `${job.job} / ${step.name}`;
        const sum = sums.get(key) ?? { job: job.job, step: step.name, secs: 0 };
        sum.secs += step.durationS;
        sums.set(key, sum);
      }
    }
    for (const [key, sum] of sums) {
      const entry = byKey.get(key) ?? { job: sum.job, step: sum.step, samples: [] };
      entry.samples.push({ index, secs: sum.secs });
      byKey.set(key, entry);
    }
  });
  return [...byKey.entries()]
    .map(([key, { job, step, samples }]) => {
      const sorted = samples.map((s) => s.secs).sort((a, b) => a - b);
      const currentP50 = median(samples.filter((s) => s.index < current).map((s) => s.secs));
      const previousP50 = median(samples.filter((s) => s.index >= current).map((s) => s.secs));
      return {
        key,
        job,
        step,
        n: samples.length,
        p50: percentile(sorted, 0.5) ?? 0,
        p95: percentile(sorted, 0.95) ?? 0,
        currentP50,
        previousP50,
        changePct: currentP50 !== null && previousP50 !== null && previousP50 > 0 ? ((currentP50 - previousP50) / previousP50) * 100 : null,
        trend: samples.slice(0, TREND_POINTS).reverse().map((s) => ({ runId: stamped[s.index]!.run.run_id, secs: s.secs })),
      };
    })
    .sort((a, b) => b.p95 - a.p95 || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
}

/** The whole history reads the report's own aggregate; a narrowed window recomputes it from the window's runs. */
export function aggregatesFor(doc: CiReportDocument, window: TimeWindow, whole: boolean): CiStepAggregate[] {
  return whole ? doc.stepAggregates : stepAggregatesOf(runsIn(doc, window));
}

export type LeaderSort = 'change' | 'p95';

export interface LeaderRow extends CiStepAggregate {
  lowSignal: boolean;
}

export interface Leaderboard {
  rows: LeaderRow[];
  lowSignal: number;
}

/** A step with no previous p50, or one under LOW_SIGNAL_S, is low signal: hidden unless asked for. */
export function leaderboard(aggregates: readonly CiStepAggregate[], sort: LeaderSort, showLowSignal: boolean): Leaderboard {
  const all = aggregates.map((a) => ({ ...a, lowSignal: a.previousP50 === null || a.previousP50 < LOW_SIGNAL_S }));
  const byChange = (a: LeaderRow, b: LeaderRow) => {
    if (a.changePct === null && b.changePct === null) return 0;
    if (a.changePct === null) return 1;
    if (b.changePct === null) return -1;
    return Math.abs(b.changePct) - Math.abs(a.changePct);
  };
  const order = (a: LeaderRow, b: LeaderRow) => (sort === 'p95' ? b.p95 - a.p95 : byChange(a, b)) || b.p95 - a.p95 || (a.key < b.key ? -1 : 1);
  return {
    rows: all.filter((r) => showLowSignal || !r.lowSignal).sort(order),
    lowSignal: all.filter((r) => r.lowSignal).length,
  };
}

/** Per-job hit rate, lowest first: the jobs that miss the most are the ones to look at. */
export function cacheBars(doc: CiReportDocument): CacheBar[] {
  return doc.jobHitRates
    .filter((j) => j.tasks > 0)
    .map((j) => ({ job: j.job, tasks: j.tasks, hitRatePct: (j.replayed / j.tasks) * 100 }))
    .sort((a, b) => a.hitRatePct - b.hitRatePct || a.job.localeCompare(b.job));
}

export interface CompilerRow {
  skin: string;
  runId: string;
  hoistedStyles: number;
  themeBoundViews: number;
  runtimeStacks: number;
  /** Change of hoisted styles from the build of the run before; null for the first build seen. */
  hoistedChange: number | null;
  /** The source files behind the stacks still at runtime, most first, at most `LEFTOVER_FILES`. */
  leftovers: { file: string; stacks: number }[];
}

const LEFTOVER_FILES = 5;

/** The newest compiler reading of each skin, with the change in hoisted styles from the reading before it; skins in name order. */
export function compilerRows(doc: CiReportDocument): CompilerRow[] {
  const bySkin = new Map<string, NonNullable<CiReportDocument['compiler']>>();
  for (const point of doc.compiler ?? []) bySkin.set(point.skin, [...(bySkin.get(point.skin) ?? []), point]);
  return [...bySkin.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([skin, points]) => {
      const [newest, before] = [...points].sort((a, b) => b.ts - a.ts || b.runId.localeCompare(a.runId));
      return {
        skin,
        runId: newest!.runId,
        hoistedStyles: newest!.hoistedStyles,
        themeBoundViews: newest!.themeBoundViews,
        runtimeStacks: newest!.runtimeStacks,
        hoistedChange: before ? newest!.hoistedStyles - before.hoistedStyles : null,
        leftovers: newest!.leftovers.slice(0, LEFTOVER_FILES),
      };
    });
}

export interface WaterfallStep {
  key: string;
  stepNo: number;
  name: string;
  job: string;
  startS: number;
  durationS: number;
  conclusion: string | null;
  idleS: number | null;
  saturatedS: number | null;
  /** The step's time less its idle time; null without a sampler reading. */
  busyS: number | null;
  commands: CiReportCommand[];
  leftPct: number;
  widthPct: number;
}

export interface WaterfallJob {
  job: string;
  conclusion: string | null;
  startS: number;
  durationS: number;
  critical: boolean;
  leftPct: number;
  widthPct: number;
  steps: WaterfallStep[];
}

export interface Waterfall {
  spanS: number;
  jobs: WaterfallJob[];
  ticks: { atS: number; pct: number }[];
  criticalPath: string[];
  hiddenSkipped: number;
  hiddenUntimed: number;
}

const TICK_STEPS = [10, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200];

function ticksOf(spanS: number): { atS: number; pct: number }[] {
  if (spanS <= 0) return [{ atS: 0, pct: 0 }];
  const step = TICK_STEPS.find((s) => spanS / s <= 6) ?? TICK_STEPS[TICK_STEPS.length - 1]!;
  return Array.from({ length: Math.floor(spanS / step) + 1 }, (_, i) => ({ atS: i * step, pct: ((i * step) / spanS) * 100 }));
}

/** Jobs as row groups, in the order they started, their steps on one time axis from the run's first step; the jobs of the critical path are flagged. */
export function waterfallOf(run: CiReportRun): Waterfall {
  const criticalPath = (run.run.critical_path_job ?? '').split(' > ').map((s) => s.trim()).filter((s) => s.length > 0);
  const ran = run.jobs.filter((j) => !isPlaceholder(j) && j.conclusion !== 'skipped');
  const timed = ran
    .map((job) => ({ job, steps: job.steps.filter((s) => s.started !== null && s.completed !== null) }))
    .filter((j) => j.steps.length > 0);
  const starts = timed.flatMap((j) => j.steps.map((s) => s.started!));
  const ends = timed.flatMap((j) => j.steps.map((s) => s.completed!));
  const origin = starts.length === 0 ? 0 : Math.min(...starts);
  const spanS = ends.length === 0 ? 0 : Math.max(...ends) - origin;
  const pct = (s: number) => (spanS === 0 ? 0 : (s / spanS) * 100);
  const jobs = timed
    .map(({ job, steps }) => {
      const startS = Math.min(...steps.map((s) => s.started!)) - origin;
      const endS = Math.max(...steps.map((s) => s.completed!)) - origin;
      return {
        job: job.job,
        conclusion: job.conclusion,
        startS,
        durationS: endS - startS,
        critical: criticalPath.includes(job.job),
        leftPct: pct(startS),
        widthPct: pct(endS - startS),
        steps: steps.map((s) => {
          const stepStart = s.started! - origin;
          const durationS = s.completed! - s.started!;
          return {
            key: `${job.job}#${s.stepNo}`,
            stepNo: s.stepNo,
            name: s.name,
            job: job.job,
            startS: stepStart,
            durationS,
            conclusion: s.conclusion,
            idleS: s.idleS,
            saturatedS: s.saturatedS,
            busyS: s.idleS === null ? null : Math.max(0, durationS - s.idleS),
            commands: s.commands,
            leftPct: pct(stepStart),
            widthPct: pct(durationS),
          };
        }),
      };
    })
    .sort((a, b) => a.startS - b.startS || a.job.localeCompare(b.job));
  return {
    spanS,
    jobs,
    ticks: ticksOf(spanS),
    criticalPath,
    hiddenSkipped: run.jobs.filter((j) => !isPlaceholder(j) && j.conclusion === 'skipped').length,
    hiddenUntimed: run.jobs.filter(isPlaceholder).length + (ran.length - timed.length),
  };
}

/** The slowest job, the one a phone opens first. */
export function slowestJob(waterfall: Waterfall): string | null {
  return [...waterfall.jobs].sort((a, b) => b.durationS - a.durationS)[0]?.job ?? null;
}

/** Wall time against the run this one was compared with, when that run is in the report. */
export function baselineChange(doc: CiReportDocument, run: CiReportRun): { runId: string; changePct: number } | null {
  const baseline = doc.runs.find((r) => r.run.run_id === run.run.baseline_run_id);
  const a = baseline?.run.wall_s ?? null;
  const b = run.run.wall_s;
  if (!baseline || a === null || b === null || a === 0) return null;
  return { runId: baseline.run.run_id, changePct: ((b - a) / a) * 100 };
}

export interface RuntimeBar {
  runId: string;
  label: string;
  minutes: number;
  failed: boolean;
}

/** The window's newest timed runs, oldest first, as wall minutes: the runtime chart's bars. */
export function runtimeBars(runs: readonly CiReportRun[], most = 30): RuntimeBar[] {
  return runs
    .filter((r) => r.run.wall_s !== null)
    .slice(0, most)
    .reverse()
    .map((r) => ({ runId: r.run.run_id, label: r.run.run_id.slice(-6), minutes: (r.run.wall_s ?? 0) / 60, failed: runStatus(r) === 'failure' }));
}
