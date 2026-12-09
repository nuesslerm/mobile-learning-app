import type { CiReportDocument, CiReportRun } from '@db/ci-store';

import { chipState, mean, spreadOf, windowsOf, within, type Figure, type Period } from '../period';

export const MAX_STEPS = 12;

export interface StepBar {
  job: string;
  step: string;
  secs: number;
  ratio: number;
}

export interface StepTiming {
  bars: StepBar[];
  hiddenSkipped: number;
  hiddenPlaceholders: number;
}

export interface CacheBar {
  job: string;
  tasks: number;
  hitRatePct: number;
}

export interface CompareRow {
  label: string;
  unit: 's' | 'n' | '%';
  a: number | null;
  b: number | null;
  changePct: number | null;
}

export function anchorOf(doc: CiReportDocument): number {
  const stamps = doc.runs.map((r) => r.ts).filter((t) => t > 0);
  return stamps.length === 0 ? doc.generatedAt : Math.max(...stamps);
}

/** The runs of the period, newest first; a run without a stamp (no job row has one) never belongs to a period. */
export function runsIn(doc: CiReportDocument, period: Period): CiReportRun[] {
  const { current } = windowsOf(period, anchorOf(doc));
  return doc.runs.filter((r) => within(r.ts, current)).sort((a, b) => b.ts - a.ts || b.run.run_id.localeCompare(a.run.run_id));
}

export function runLabel(run: CiReportRun): string {
  return `${run.run.workflow ?? 'run'} ${run.run.run_id.slice(-6)}`;
}

/** The slowest steps of a run as bars, and how many jobs it hides: skipped ones, and the sampler placeholders that carry no stamp. */
export function stepTiming(run: CiReportRun): StepTiming {
  const placeholders = run.jobs.filter((j) => j.ts === 0).length;
  const skipped = run.jobs.filter((j) => j.ts !== 0 && j.conclusion === 'skipped').length;
  const timed = run.jobs
    .filter((j) => j.ts !== 0 && j.conclusion !== 'skipped')
    .flatMap((j) => j.steps.map((s) => ({ job: j.job, step: s.name, secs: s.durationS ?? 0 })))
    .filter((s) => s.secs > 0)
    .sort((a, b) => b.secs - a.secs)
    .slice(0, MAX_STEPS);
  const top = timed[0]?.secs ?? 0;
  return {
    bars: timed.map((s) => ({ ...s, ratio: top === 0 ? 0 : s.secs / top })),
    hiddenSkipped: skipped,
    hiddenPlaceholders: placeholders,
  };
}

/** Per-job hit rate, lowest first: the jobs that miss the most are the ones to look at. */
export function cacheBars(doc: CiReportDocument): CacheBar[] {
  return doc.jobHitRates
    .filter((j) => j.tasks > 0)
    .map((j) => ({ job: j.job, tasks: j.tasks, hitRatePct: (j.replayed / j.tasks) * 100 }))
    .sort((a, b) => a.hitRatePct - b.hitRatePct || a.job.localeCompare(b.job));
}

const change = (a: number | null, b: number | null): number | null => (a === null || b === null || a === 0 ? null : ((b - a) / a) * 100);

export function compareRuns(a: CiReportRun, b: CiReportRun): CompareRow[] {
  const failed = (r: CiReportRun) => r.jobs.filter((j) => j.conclusion === 'failure').length;
  const row = (label: string, unit: CompareRow['unit'], x: number | null, y: number | null): CompareRow => ({ label, unit, a: x, b: y, changePct: change(x, y) });
  return [
    row('Wall time', 's', a.run.wall_s, b.run.wall_s),
    row('Runner time', 's', a.run.runner_s, b.run.runner_s),
    row('Queue time', 's', a.run.queue_s_total, b.run.queue_s_total),
    row('Critical path', 's', a.run.critical_path_s, b.run.critical_path_s),
    row('Parallel efficiency', '%', a.run.parallel_efficiency === null ? null : a.run.parallel_efficiency * 100, b.run.parallel_efficiency === null ? null : b.run.parallel_efficiency * 100),
    row('Failed jobs', 'n', failed(a), failed(b)),
  ];
}

export function ciFigures(doc: CiReportDocument, period: Period): Figure[] {
  const { current, prior } = windowsOf(period, anchorOf(doc));
  const inWindow = (window: { from: number; to: number }) => doc.runs.filter((r) => within(r.ts, window));
  const walls = (runs: CiReportRun[]) => runs.map((r) => r.run.wall_s).filter((v): v is number => v !== null);
  const failures = (runs: CiReportRun[]) => runs.filter((r) => r.jobs.some((j) => j.conclusion === 'failure')).length;
  const now = inWindow(current);
  const before = inWindow(prior);
  const wallNow = mean(walls(now));
  const wallBefore = mean(walls(before));
  const wallDelta = change(wallBefore, wallNow);
  const spread = spreadOf([...walls(now), ...walls(before)]);
  const runsDelta = before.length === 0 ? null : change(before.length, now.length);
  const failDelta = before.length === 0 ? null : change(failures(before), failures(now));
  return [
    { id: 'wall', label: 'Wall time', unit: 's', value: wallNow, deltaPct: wallDelta, spreadPct: spread, state: chipState(wallDelta, spread) },
    { id: 'runs', label: 'Runs', unit: '', value: now.length, deltaPct: runsDelta, spreadPct: null, state: runsDelta === null ? 'none' : 'moved' },
    { id: 'failed', label: 'Failed runs', unit: '', value: failures(now), deltaPct: failDelta, spreadPct: null, state: failDelta === null ? 'none' : 'moved' },
  ];
}
