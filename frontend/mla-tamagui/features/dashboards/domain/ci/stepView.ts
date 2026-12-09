import type { CiChildAggregate, CiReportCommand, CiReportDocument, CiReportRun, CiReportStep, CiStepAggregate } from '@db/ci-store';

import { stepAggregatesOf, waterfallOf } from './ciView';

/** How many slowest runs and newest command lists a step page lists. */
export const SLOWEST_RUNS = 5;
export const COMMAND_RUNS = 3;

/** A step's address in a route: its aggregate key as one path segment. Static hosts decode %2F into a path
 * separator, so the key's slashes travel as `~` (a literal `~` stays escaped). */
export function stepRouteId(key: string): string {
  return encodeURIComponent(key).replaceAll('~', '%7E').replaceAll('%2F', '~');
}

export function stepKeyOf(routeId: string): string {
  try {
    return decodeURIComponent(routeId.replaceAll('~', '%2F'));
  } catch {
    return routeId;
  }
}

export interface StepRun {
  runId: string;
  ts: number;
  sha: string;
  secs: number;
  step: CiReportStep;
}

export interface StepPage {
  aggregate: CiStepAggregate;
  /** Every run of the report that ran the step, newest first. */
  runs: StepRun[];
  children: CiChildAggregate[];
  slowest: StepRun[];
  /** The newest runs that kept their commands and recorded some for this step. */
  commands: { runId: string; ts: number; commands: CiReportCommand[] }[];
  /** Over 2 min p50 with no breakdown: the report names it as uncovered. */
  uncovered: boolean;
  longStepS: number;
}

function stepOf(run: CiReportRun, job: string, step: string): CiReportStep | null {
  const steps = run.jobs.find((j) => j.job === job)?.steps.filter((s) => s.name === step && s.durationS !== null && s.conclusion !== 'skipped') ?? [];
  if (steps.length === 0) return null;
  const longest = [...steps].sort((a, b) => (b.durationS ?? 0) - (a.durationS ?? 0))[0]!;
  const children = steps.flatMap((s) => s.children ?? []);
  return { ...longest, durationS: steps.reduce((sum, s) => sum + (s.durationS ?? 0), 0), children: children.length > 0 ? children : longest.children };
}

/** Everything a step page shows, from the report's aggregate of the step (or the runs when the report has none) and the runs that ran it. */
export function stepPageOf(doc: CiReportDocument, key: string): StepPage | null {
  const aggregate = doc.stepAggregates.find((a) => a.key === key) ?? stepAggregatesOf(doc.runs).find((a) => a.key === key);
  if (!aggregate) return null;
  const runs: StepRun[] = doc.runs
    .filter((r) => r.ts > 0)
    .flatMap((run) => {
      const step = stepOf(run, aggregate.job, aggregate.step);
      return step ? [{ runId: run.run.run_id, ts: run.ts, sha: run.sha, secs: step.durationS ?? 0, step }] : [];
    });
  const commands = doc.runs
    .filter((r) => r.commandsKept)
    .flatMap((run) => {
      const step = stepOf(run, aggregate.job, aggregate.step);
      return step && step.commands.length > 0 ? [{ runId: run.run.run_id, ts: run.ts, commands: step.commands }] : [];
    })
    .slice(0, COMMAND_RUNS);
  return {
    aggregate,
    runs,
    children: aggregate.children ?? [],
    slowest: [...runs].sort((a, b) => b.secs - a.secs || b.ts - a.ts).slice(0, SLOWEST_RUNS),
    commands,
    uncovered: (doc.uncovered ?? []).includes(key),
    longStepS: doc.longStepS ?? 120,
  };
}

/** A lane chart's lanes and segments, on epoch seconds. */
export interface Trace {
  lanes: { key: string; label: string; group?: string; color?: 'primary' | 'accent' | 'destructive' | 'muted' }[];
  segments: { key: string; lane: string; start: number; end: number; label: string; muted?: boolean }[];
}

const failed = (conclusion: string | null) => conclusion === 'failure' || conclusion === 'failed';

/** A run as lanes: one per job that ran, then one per timed step of the opened job, each step lane in red when it failed. */
export function runTrace(run: CiReportRun, openedJob: string | null): Trace {
  const waterfall = waterfallOf(run);
  if (waterfall.jobs.length === 0) return { lanes: [], segments: [] };
  const origin = Math.min(...run.jobs.flatMap((j) => j.steps.map((s) => s.started ?? Infinity)));
  const lanes: Trace['lanes'] = waterfall.jobs.map((j) => ({ key: `job:${j.job}`, label: j.job, group: 'Jobs', color: failed(j.conclusion) ? 'destructive' : j.critical ? 'accent' : 'primary' }));
  const segments: Trace['segments'] = waterfall.jobs.map((j) => ({ key: `job:${j.job}`, lane: `job:${j.job}`, start: origin + j.startS, end: origin + j.startS + j.durationS, label: j.job }));
  const opened = waterfall.jobs.find((j) => j.job === openedJob);
  if (opened) {
    for (const s of opened.steps.filter((x) => x.durationS >= 1)) {
      lanes.push({ key: `step:${s.key}`, label: s.name, group: `Steps of ${opened.job}`, color: failed(s.conclusion) ? 'destructive' : 'accent' });
      segments.push({ key: `step:${s.key}`, lane: `step:${s.key}`, start: origin + s.startS, end: origin + s.startS + s.durationS, label: s.name });
    }
  }
  return { lanes, segments };
}

/** One run of a step: its units as lanes, longest first, each a segment per span; a replayed unit is muted. */
export function stepTrace(run: StepRun): Trace {
  const children = run.step.children ?? [];
  const total = new Map<string, number>();
  for (const c of children) total.set(c.name, (total.get(c.name) ?? 0) + (c.endedMs - c.startedMs));
  const names = [...total.keys()].sort((a, b) => total.get(b)! - total.get(a)! || a.localeCompare(b));
  return {
    lanes: names.map((name) => ({ key: name, label: name, color: children.some((c) => c.name === name && c.outcome === 'failed') ? 'destructive' : 'accent' })),
    segments: children.map((c, i) => ({ key: `${c.name}#${i}`, lane: c.name, start: c.startedMs / 1000, end: c.endedMs / 1000, label: c.name, muted: c.outcome === 'hit' })),
  };
}

/** The newest run of the step that broke it down, else the newest run. */
export function traceRunOf(page: StepPage): StepRun | null {
  return page.runs.find((r) => (r.step.children ?? []).length > 0) ?? page.runs[0] ?? null;
}
