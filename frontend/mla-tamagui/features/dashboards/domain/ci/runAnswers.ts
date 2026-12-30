import type { CiPhase, CiRunHead, CiRunIndex, CiRunJob, CiRunPage } from '@db/ci-store';

import { jobSeconds, loadOf, type JobLoad } from './runTimeline';

/** The run to open with: the newest that was not taken over by a newer push. */
export function newestRun(index: CiRunIndex): CiRunHead | null {
  return index.runs.find((run) => run.conclusion !== 'cancelled') ?? index.runs[0] ?? null;
}

export type RunStatus = 'success' | 'failure' | 'cancelled';

export const statusOf = (run: CiRunHead): RunStatus => (run.conclusion === 'failure' || run.conclusion === 'cancelled' ? run.conclusion : 'success');

export const STATUS_WORDS: Record<RunStatus, string> = { success: 'Passed', failure: 'Failed', cancelled: 'Cancelled' };

export const targetTotal = ({ targets: t }: CiRunHead): number => t.ran + t.replayed + t.failed + (t.saved ?? 0) + (t.elsewhere ?? 0);

export interface Cause {
  /** A changed file, or a reason that is no file. */
  what: string;
  isFile: boolean;
  targets: number;
}

export interface Why {
  /** Targets a job was started for. */
  planned: number;
  total: number;
  causes: Cause[];
  /** False for a run planned before plans were kept. */
  known: boolean;
}

const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** Why the run had work: the files the most of its targets read, and the reasons that are no file. */
export function whyOf(page: CiRunPage): Why {
  const targets = page.jobs.flatMap((job) => job.targets);
  const causes = new Map<string, Cause>();
  const count = (what: string, isFile: boolean) => {
    const cause = causes.get(what) ?? { what, isFile, targets: 0 };
    causes.set(what, { ...cause, targets: cause.targets + 1 });
  };
  for (const { reason } of targets) {
    if (!reason) continue;
    if (reason.changed.length > 0) reason.changed.forEach((file) => count(file, true));
    else count(sentence(reason.why.replace(/ since [0-9a-f]{7,40}.*$/, '')), false);
  }
  const reasoned = targets.filter((t) => t.reason !== null).length;
  // a job also runs builds nobody planned; before plans were kept there is nothing to tell them apart by
  const planned = page.plan === null ? targets.length : reasoned;
  return {
    planned,
    total: page.plan === null ? Math.max(planned, targetTotal(page.run)) : planned + (page.run.targets.saved ?? 0) + (page.run.targets.elsewhere ?? 0),
    causes: [...causes.values()].sort((a, b) => b.targets - a.targets || a.what.localeCompare(b.what)),
    known: page.plan !== null || reasoned > 0,
  };
}

export interface Where {
  /** The time until the run finished, by what the jobs that decided it were doing. */
  phases: { phase: CiPhase; seconds: number }[];
  slowest: { job: CiRunJob; seconds: number; load: JobLoad | null } | null;
}

/** Walks the deciding jobs first to last: each counts from the moment the one before it was done. */
export function whereOf(page: CiRunPage): Where {
  const seconds = new Map<CiPhase, number>();
  let doneS = 0;
  for (const name of page.chain) {
    const job = page.jobs.find((j) => j.job === name);
    if (!job) continue;
    for (const step of job.steps) {
      const length = step.toS - Math.max(step.fromS, doneS);
      if (length > 0) seconds.set(step.phase, (seconds.get(step.phase) ?? 0) + length);
    }
    doneS = Math.max(doneS, job.toS);
  }
  const slowest = page.jobs.reduce<CiRunJob | null>((most, job) => (most === null || jobSeconds(job) > jobSeconds(most) ? job : most), null);
  return {
    phases: [...seconds].map(([phase, s]) => ({ phase, seconds: s })),
    slowest: slowest && { job: slowest, seconds: jobSeconds(slowest), load: loadOf(slowest, page.levels) },
  };
}

export interface CacheAnswer {
  /** Targets that did not have to run again, saved before planning or replayed by a job. */
  reused: number;
  total: number;
  compiler: { hits: number; asked: number } | null;
  writes: number;
  refused: number;
  /** Why the cache was off, when it was. */
  off: string | null;
}

export function cacheOf(page: CiRunPage): CacheAnswer {
  const compiler = page.caches.find((c) => c.cache === 'compiler');
  const sum = (key: 'writes' | 'refused') => page.caches.reduce((total, cache) => total + cache[key], 0);
  return {
    reused: (page.run.targets.saved ?? 0) + page.run.targets.replayed,
    total: targetTotal(page.run),
    compiler: compiler && compiler.hits + compiler.misses > 0 ? { hits: compiler.hits, asked: compiler.hits + compiler.misses } : null,
    writes: sum('writes'),
    refused: sum('refused'),
    off: page.plan?.cacheOff ?? null,
  };
}

export type JobFailure = { job: string; step: string; lines: string[] };

/** Why the run failed, by job. A job that began after another one had failed, as the gate does, failed because of it and is left out. */
export function failuresOf({ jobs }: Pick<CiRunPage, 'jobs'>): JobFailure[] {
  const failed = jobs.flatMap((job) => (job.failure ? [{ ...job.failure, job: job.job, fromS: job.fromS, toS: job.toS }] : []));
  const firstEnd = Math.min(...failed.map((f) => f.toS));
  return failed.filter((f) => f.fromS < firstEnd).map(({ job, step, excerpt }) => ({ job, step, lines: excerpt.split('\n').filter((line) => line.trim() !== '') }));
}

export const runLogsUrl = (runId: string) => `https://github.com/nuesslerm/mobile-learning-app/actions/runs/${runId}`;
