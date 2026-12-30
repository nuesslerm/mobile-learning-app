import type { CiPhase, CiRunJob, CiRunLevels, CiRunPage, CiRunTarget } from '@db/ci-store';

/** The stretch of the run the chart shows, in seconds after its start. */
export interface TimeView {
  fromS: number;
  toS: number;
}

export interface Placed {
  leftPct: number;
  widthPct: number;
}

const MIN_SPAN_S = 10;
const TICK_STEPS = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600];

export const wholeRun = (page: CiRunPage): TimeView => ({ fromS: 0, toS: Math.max(MIN_SPAN_S, page.run.wallS) });

const spanWithin = (span: number, wallS: number) => Math.min(Math.max(span, MIN_SPAN_S), Math.max(wallS, MIN_SPAN_S));

function within(fromS: number, length: number, wallS: number): TimeView {
  const start = Math.min(Math.max(0, fromS), Math.max(0, wallS - length));
  return { fromS: start, toS: start + length };
}

/** Shows `factor` times as long a stretch around `centreS`; less than 1 zooms in. */
export function zoomBy(view: TimeView, factor: number, centreS: number, wallS: number): TimeView {
  const span = spanWithin((view.toS - view.fromS) * factor, wallS);
  const share = (centreS - view.fromS) / (view.toS - view.fromS);
  return within(centreS - span * Math.min(1, Math.max(0, share)), span, wallS);
}

export function panBy(view: TimeView, share: number, wallS: number): TimeView {
  const span = view.toS - view.fromS;
  return within(view.fromS + span * share, span, wallS);
}

/** Where a stretch of time sits in the view; null when it is outside it. */
export function place(fromS: number, toS: number, view: TimeView): Placed | null {
  const span = view.toS - view.fromS;
  const from = Math.max(fromS, view.fromS);
  const to = Math.min(toS, view.toS);
  return to < from || (to === from && toS > fromS) ? null : { leftPct: ((from - view.fromS) / span) * 100, widthPct: ((to - from) / span) * 100 };
}

export function ticksOf(view: TimeView, most = 8): { atS: number; pct: number }[] {
  const span = view.toS - view.fromS;
  const step = TICK_STEPS.find((s) => span / s <= most) ?? 7200;
  const first = Math.ceil(view.fromS / step) * step;
  return Array.from({ length: Math.floor((view.toS - first) / step) + 1 }, (_, i) => first + i * step).map((atS) => ({ atS, pct: ((atS - view.fromS) / span) * 100 }));
}

/** `4:05`, minutes and seconds after the run began. */
export function clockOf(seconds: number): string {
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}

/** Cancelled while it still waited, so no machine ever worked on it. */
export const neverStarted = (job: CiRunJob): boolean => job.conclusion === 'cancelled' && job.steps.every((step) => step.phase === 'waiting' || step.phase === 'queue');

export const jobSeconds = (job: CiRunJob): number => (neverStarted(job) ? 0 : job.toS - job.fromS);

/** Whether a text holds every word of the query, in any order; an empty query is held by all. */
function matcher(query: string): (text: string) => boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return (text) => words.every((word) => text.toLowerCase().includes(word));
}

/** The jobs whose name, or one of whose targets, holds every word of the query. */
export function jobsMatching(page: CiRunPage, query: string, onlyChain: boolean): CiRunJob[] {
  const holds = matcher(query);
  return page.jobs.filter((job) => (!onlyChain || page.chain.includes(job.job)) && (holds(job.job) || job.targets.some((t) => holds(t.target))));
}

/** The targets of a found job that match; all of them when the query named the job instead. */
export function targetsMatching(job: CiRunJob, query: string): CiRunTarget[] {
  const holds = matcher(query);
  const found = job.targets.filter((t) => holds(t.target));
  return found.length === 0 ? job.targets : found;
}

export interface JobLoad {
  peakCpu: number;
  peakAtS: number;
  /** What ran when the machine was busiest: its targets, else the step it was in. */
  running: string[];
  peakMemMb: number;
  idleS: number;
  /** The phases the machine sat idle in, the longest first. */
  idleIn: { phase: CiPhase; seconds: number }[];
}

const phaseAt = (job: CiRunJob, atS: number) => job.steps.find((s) => s.fromS <= atS && atS < s.toS);

/** How hard a job's machine worked; null when it kept no readings. */
export function loadOf(job: CiRunJob, levels: CiRunLevels): JobLoad | null {
  const readings = job.readings;
  if (!readings || readings.atS.length === 0) return null;
  let peak = 0;
  const idle = new Map<CiPhase, number>();
  readings.cpu.forEach((cpu, i) => {
    if (cpu > (readings.cpu[peak] ?? 0)) peak = i;
    const phase = phaseAt(job, readings.atS[i] ?? 0)?.phase;
    if (phase && cpu < levels.idleCpuPct) idle.set(phase, (idle.get(phase) ?? 0) + levels.sampleS);
  });
  const peakAtS = readings.atS[peak] ?? 0;
  const targets = job.targets.filter((t) => t.fromS !== null && t.toS !== null && t.fromS <= peakAtS && peakAtS <= t.toS).map((t) => t.target);
  const step = phaseAt(job, peakAtS)?.name;
  const idleIn = [...idle].map(([phase, seconds]) => ({ phase, seconds })).sort((a, b) => b.seconds - a.seconds);
  return {
    peakCpu: readings.cpu[peak] ?? 0,
    peakAtS,
    running: targets.length > 0 || step === undefined ? targets : [step],
    peakMemMb: Math.max(...readings.memMb),
    idleS: idleIn.reduce((sum, { seconds }) => sum + seconds, 0),
    idleIn,
  };
}
