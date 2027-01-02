import { describe, expect, it } from 'vitest';

import { cacheCosts, jobOf, runPage, targetOf } from '../../testing/runPages';
import { costLines } from '../ci/costs';
import { cacheOf, failuresOf, newestRun, whereOf, whyOf } from '../ci/runAnswers';

const page = runPage('1');

describe('why a run had work', () => {
  it('given planned targets with their reasons, when asked why, then the file the most of them read leads and a reason that is no file is counted beside it', () => {
    expect(whyOf(page)).toEqual({
      planned: 4,
      total: 100,
      known: true,
      causes: [
        { what: 'shared/Button.tsx', isFile: true, targets: [expect.any(String), expect.any(String), expect.any(String)] },
        { what: 'app/home.tsx', isFile: true, targets: [expect.any(String)] },
        { what: 'No earlier run is known', isFile: false, targets: [expect.any(String)] },
      ],
    });
  });

  it('given reasons that name different commits, when asked why, then the same reason is counted once', () => {
    const reason = (sha: string) => ({ why: `its definition, a package or a tool version changed since ${sha}`, changed: [], changedCount: 0, expectedS: null, measured: false });
    const jobs = [jobOf('tests 1/1', [['tests', 0, 9]], { targets: [targetOf('a', 0, 4, { reason: reason('1a2b3c4d5') }), targetOf('b', 4, 9, { reason: reason('9f8e7d6c5') })] })];

    expect(whyOf(runPage('2', {}, { jobs })).causes).toEqual([{ what: 'Its definition, a package or a tool version changed', isFile: false, targets: ['a', 'b'] }]);
  });

  it('given a run from before plans were kept, when asked why, then it is not known', () => {
    const old = runPage('3', { targets: { ran: 0, replayed: 0, failed: 0, saved: null, elsewhere: null } }, { plan: null, jobs: [jobOf('setup', [['setup', 0, 9]])] });

    expect(whyOf(old)).toMatchObject({ planned: 0, total: 0, known: false });
  });
});

describe('where the time of a run went', () => {
  it('given the jobs that decided the finish, when their time is split, then every second until the finish is counted once', () => {
    const { phases, slowest } = whereOf(page);

    expect(phases).toEqual([{ phase: 'queue', seconds: 15 }, { phase: 'setup', seconds: 95 }, { phase: 'build', seconds: 40 }, { phase: 'tests', seconds: 140 }, { phase: 'upload', seconds: 10 }]);
    expect(phases.reduce((sum, p) => sum + p.seconds, 0)).toBe(page.run.wallS);
    expect([slowest?.job.job, slowest?.seconds, slowest?.load?.peakAtS]).toEqual(['browser 1/1', 190, 200]);
  });
});

describe('what the caches did for a run', () => {
  it('given saved and replayed targets and compilations, when asked, then each is a part of its whole', () => {
    expect(cacheOf(page)).toEqual({ reused: 97, total: 100, compiler: { hits: 90, asked: 100 }, writes: 12, refused: 0, off: null });
  });

  it('given nothing was compiled and the cache was off, when asked, then it says why and leaves the compiler out', () => {
    const off = runPage('4', {}, { caches: [], plan: { workS: 1, atOnce: 1, unmeasuredS: 30, cacheOff: 'the monthly spending limit was reached' } });

    expect(cacheOf(off)).toMatchObject({ compiler: null, off: 'the monthly spending limit was reached' });
  });

  it('given what each provider cost, when it is put in words, then a provider that did not answer is not shown as free', () => {
    expect(costLines(cacheCosts).map((l) => `${l.provider} ${l.amount}`)).toEqual(['Azure €12.20', 'Cloudflare R2 $0.00', 'Backblaze B2 not reported']);
  });
});

describe('the run to open with', () => {
  it('given the newest run was taken over by a newer push, when one is picked, then it is the newest that finished', () => {
    const runs = [runPage('9', { conclusion: 'cancelled' }).run, runPage('8', { conclusion: 'failure' }).run, runPage('7').run];

    expect(newestRun({ schema: 1, generatedAt: 0, runs })?.runId).toBe('8');
    expect(newestRun({ schema: 1, generatedAt: 0, runs: runs.slice(0, 1) })?.runId).toBe('9');
    expect(newestRun({ schema: 1, generatedAt: 0, runs: [] })).toBeNull();
  });
});

describe('why a run failed', () => {
  it('given two failed jobs and the gate that began after them, when asked why, then the two answer with the lines of their logs and the gate is left out', () => {
    const failure = (excerpt: string) => ({ conclusion: 'failure', failure: { step: 'Run the targets', excerpt } });
    const jobs = [
      jobOf('tests 1/2', [['tests', 0, 90]], failure('error: a is missing\n\nFailed tasks: app:lint')),
      jobOf('tests 2/2', [['tests', 10, 100]], failure('')),
      jobOf('gate', [['tests', 101, 103]], failure('exit code 1')),
    ];

    expect(failuresOf({ jobs })).toEqual([
      { job: 'tests 1/2', step: 'Run the targets', lines: ['error: a is missing', 'Failed tasks: app:lint'] },
      { job: 'tests 2/2', step: 'Run the targets', lines: [] },
    ]);
  });

  it('given a run whose jobs passed, when asked why it failed, then there is nothing to say', () => {
    expect(failuresOf(page)).toEqual([]);
  });
});
