import type { CiPhase, CiRunHead, CiRunJob, CiRunPage, CiRunStep, CiRunTarget } from '@db/ci-store';

import type { CacheCosts } from '../domain/ci/costs';

export const cacheCosts: CacheCosts = {
  ok: true,
  schemaVersion: 1,
  generatedAt: '2026-12-30T07:00:00Z',
  providers: [{ provider: 'azure', ok: true, currency: 'EUR', spend: 12.2 }, { provider: 'r2', ok: true, currency: 'USD', spend: 0 }, { provider: 'b2', ok: false }],
};

type Span = readonly [phase: CiPhase, fromS: number, toS: number, name?: string];

const stepOf = ([phase, fromS, toS, name]: Span): CiRunStep => ({ name: name ?? `${phase} step`, phase, fromS, toS, conclusion: phase === 'waiting' || phase === 'queue' ? null : 'success', idleS: null });

/** A job from what it did when; it starts where its waiting ends. */
export function jobOf(job: string, spans: readonly Span[], rest: Partial<CiRunJob> = {}): CiRunJob {
  const steps = spans.map(stepOf);
  const start = steps.find((s) => s.phase !== 'waiting' && s.phase !== 'queue') ?? steps.at(-1);
  return { job, jobGroup: job.split(' ')[0] ?? job, conclusion: 'success', fromS: start?.fromS ?? 0, toS: steps.at(-1)?.toS ?? 0, steps, targets: [], cores: 4, memTotalMb: null, readings: null, failure: null, ...rest };
}

export function targetOf(target: string, fromS: number | null, toS: number | null, rest: Partial<CiRunTarget> = {}): CiRunTarget {
  return { target, hash: `hash-of-${target}`, outcome: 'ran', fromS, toS, cpuS: null, reason: null, ...rest };
}

export const because = (changed: string[], why = `${changed.length} files it reads changed since 1a2b3c4d5`, changedCount = changed.length) => ({ why, changed, changedCount, expectedS: 40, measured: true });

/** A run of five minutes: setup, then two test jobs and the browser job that decided the finish. */
export function runPage(runId: string, run: Partial<CiRunHead> = {}, rest: Partial<Omit<CiRunPage, 'run'>> = {}): CiRunPage {
  const skin = because(['shared/Button.tsx']);
  const jobs = rest.jobs ?? [
    jobOf('setup', [['queue', 0, 5], ['setup', 5, 60], ['build', 60, 100, "This commit's wf"]]),
    jobOf('browser 1/1', [['waiting', 0, 100], ['queue', 100, 110], ['setup', 110, 150], ['tests', 150, 290, 'Run the e2e tests'], ['upload', 290, 300]], {
      targets: [
        targetOf('app:e2e:home', 150, 230, { reason: because(['shared/Button.tsx', 'app/home.tsx'], '4 files it reads changed since 1a2b3c4d5', 4), cpuS: 95 }),
        targetOf('app:e2e:settings', 230, 290, { reason: skin }),
      ],
      memTotalMb: 16_384,
      readings: { atS: [115, 120, 200, 295], cpu: [5, 10, 97, 4], memMb: [1024, 2048, 6144, 3072], psiCpu: [null, null, null, null] },
    }),
    jobOf('tests 1/2', [['waiting', 0, 100], ['setup', 100, 120], ['tests', 120, 200]], { targets: [targetOf('skin:test', 120, 200, { reason: skin })] }),
    jobOf('tests 2/2', [['waiting', 0, 100], ['setup', 100, 130], ['tests', 130, 180]], { targets: [targetOf('wf:clippy', 130, 180, { outcome: 'replayed', reason: { ...because([]), why: 'no earlier run is known' } })] }),
  ];
  return {
    schema: 1,
    generatedAt: 0,
    previous: null,
    plan: { workS: 210, atOnce: 40, unmeasuredS: 30, cacheOff: null },
    chain: ['setup', 'browser 1/1'],
    levels: { idleCpuPct: 25, saturatedCpuPct: 90, saturatedPsiPct: 20, sampleS: 5 },
    caches: [{ cache: 'compiler', hits: 90, misses: 10, writes: 12, refused: 0 }],
    ...rest,
    jobs,
    run: {
      runId,
      sha: `${runId}aaaaaaaaaaaa`,
      title: `Commit of run ${runId}`,
      startedAt: 1_798_612_941,
      wallS: 300,
      runnerS: 620,
      conclusion: 'success',
      jobs: jobs.length,
      failedJobs: [],
      targets: { ran: 3, replayed: 1, failed: 0, saved: 96, elsewhere: 0 },
      ...run,
    },
  };
}
