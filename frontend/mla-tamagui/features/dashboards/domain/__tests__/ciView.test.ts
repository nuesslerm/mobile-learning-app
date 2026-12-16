import type { CiReportRun } from '@db/ci-store';
import { realCiReportDocument } from '@db/ci-store/testing';
import { ciReportEnvelopeSchema } from '@db/ci-store';
import { describe, expect, it } from 'vitest';

import { compilerRows, leaderboard, stepAggregatesOf, waterfallOf } from '../ci/ciView';
import { stripOf, tapBucket, windowOf, within } from '../timeWindow';

const real = ciReportEnvelopeSchema.parse(realCiReportDocument);

function run(id: string, ts: number, steps: { job?: string; name: string; secs: number; conclusion?: string }[], jobConclusion = 'success'): CiReportRun {
  const base = structuredClone(real.runs[0]!);
  base.run.run_id = id;
  base.ts = ts;
  base.jobs = [
    {
      job: 'build',
      secs: 0,
      conclusion: jobConclusion,
      ts,
      steps: steps.map((s, i) => ({ stepNo: i + 1, name: s.name, started: ts, completed: ts + s.secs, durationS: s.secs, conclusion: s.conclusion ?? 'success', idleS: null, saturatedS: null, commands: [] })),
    },
  ];
  return base;
}

describe('the step aggregate over a window', () => {
  it('given three runs newest first, when aggregated, then the newer two are current, a repeated step name sums within its run and p95 is the nearest rank', () => {
    const runs = [run('3', 30, [{ name: 'test', secs: 10 }, { name: 'test', secs: 2 }]), run('2', 20, [{ name: 'test', secs: 8 }]), run('1', 10, [{ name: 'test', secs: 4 }])];

    const [test] = stepAggregatesOf(runs);

    expect(test).toMatchObject({ key: 'build / test', n: 3, p50: 8, p95: 12, currentP50: 8, previousP50: 4, changePct: 100 });
    expect(test!.trend).toEqual([{ runId: '1', secs: 4 }, { runId: '2', secs: 8 }, { runId: '3', secs: 12 }]);
  });

  it('given a skipped job and a skipped step, when aggregated, then neither gives a sample', () => {
    const runs = [run('2', 20, [{ name: 'lint', secs: 5, conclusion: 'skipped' }]), run('1', 10, [{ name: 'lint', secs: 7 }], 'skipped')];

    expect(stepAggregatesOf(runs)).toEqual([]);
  });

  it('given rows of 2 s and 20 s previous p50, when ranked by change, then the short one counts as low signal and is left out', () => {
    const base = { job: 'j', n: 4, p50: 1, p95: 1, currentP50: 1, trend: [] };
    const board = leaderboard([{ ...base, key: 'a', step: 'a', previousP50: 2, changePct: 400 }, { ...base, key: 'b', step: 'b', previousP50: 20, changePct: -10 }], 'change', false);

    expect(board.rows.map((r) => r.key)).toEqual(['b']);
    expect(board.lowSignal).toBe(1);
  });
});

describe('the waterfall of a run', () => {
  it('given the real newest run, when laid out, then each job starts at or after the first step and the critical path jobs are flagged', () => {
    const waterfall = waterfallOf(real.runs[0]!);

    expect(Math.min(...waterfall.jobs.map((j) => j.startS))).toBe(0);
    expect(waterfall.jobs.filter((j) => j.critical).map((j) => j.job).sort()).toEqual(['eas-update-ios', 'iOS simulator sample 1', 'plan', 'trigger', 'wf-build']);
    expect(waterfall.jobs.every((j) => j.leftPct + j.widthPct <= 100.0001)).toBe(true);
  });
});

describe('the time-window strip', () => {
  it('given stamps 0 to 99 s apart, when the last bucket is tapped twice, then the window holds only the newest stamp', () => {
    const strip = stripOf([100, 131, 199]);
    const first = tapBucket(null, 23);
    const second = tapBucket(first.anchor, 23);

    const window = windowOf(strip, second.range);

    expect([100, 131, 199].filter((t) => within(t, window))).toEqual([199]);
    expect(strip.buckets.reduce((n, b) => n + b.count, 0)).toBe(3);
  });
});

describe('the compiler card rows', () => {
  const point = (runId: string, ts: number, skin: string, hoistedStyles: number) => ({ runId, ts, skin, runtimeStacks: 100, hoistedStyles, themeBoundViews: 208, bundleBytes: 14_000_000, leftovers: [] });

  it('given two builds of tamagui and one of orca, when the rows are made, then each skin shows its newest build, tamagui with the change from the one before, in name order', () => {
    const doc = { ...real, compiler: [point('1', 10, 'tamagui', 484), point('2', 20, 'tamagui', 619), point('2', 20, 'orca', 0)] };

    const rows = compilerRows(doc);

    expect(rows.map((r) => [r.skin, r.runId, r.hoistedStyles, r.hoistedChange])).toEqual([['orca', '2', 0, null], ['tamagui', '2', 619, 135]]);
  });

  it('given a build with seven leftover files, when the rows are made, then the row lists the five with the most stacks', () => {
    const leftovers = Array.from({ length: 7 }, (_, i) => ({ file: `f${i}.tsx`, stacks: 7 - i }));
    const doc = { ...real, compiler: [{ ...point('1', 10, 'tamagui', 619), leftovers }] };

    const [row] = compilerRows(doc);

    expect(row!.leftovers.map((l) => l.file)).toEqual(['f0.tsx', 'f1.tsx', 'f2.tsx', 'f3.tsx', 'f4.tsx']);
  });

  it('given a document without compiler readings, when the rows are made, then there are none', () => {
    expect(compilerRows({ ...real, compiler: undefined })).toEqual([]);
  });
});
