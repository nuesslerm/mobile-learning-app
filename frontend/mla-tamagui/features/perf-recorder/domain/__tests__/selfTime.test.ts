import { describe, expect, it } from 'vitest';
import { profileOf, selfTimeByFunction, sinceLast } from '../selfTime';

const profile = {
  nodes: [
    { id: 1, callFrame: { functionName: 'renderRow' } },
    { id: 2, callFrame: { functionName: '' } },
  ],
  samples: [1, 1, 2, 1],
  timeDeltas: [1000, 2000, 500, 1500],
};

describe('selfTime', () => {
  it('given a sampled profile when totalled then each function gets the time of its samples', () => {
    expect(Object.fromEntries(selfTimeByFunction(profile))).toEqual({ renderRow: 4.5, '(anonymous)': 0.5 });
  });

  it('given a Chrome trace with profile chunks when read then it yields the same profile as a bare one', () => {
    const trace = { traceEvents: [{ name: 'Other' }, { name: 'ProfileChunk', args: { data: { cpuProfile: { nodes: profile.nodes, samples: profile.samples }, timeDeltas: profile.timeDeltas } } }] };
    expect(profileOf(trace)).toEqual(profile);
  });

  it('given a trace with no profile when read then nothing comes back', () => {
    expect(profileOf({ traceEvents: [] })).toBeNull();
  });

  it('given a profiler that keeps accumulating when diffed then only the new time is reported, ranked', () => {
    const before = new Map([['a', 5], ['b', 1]]);
    const now = new Map([['a', 7], ['b', 1], ['c', 3]]);
    expect(sinceLast(before, now, 2)).toEqual([{ name: 'c', selfMs: 3 }, { name: 'a', selfMs: 2 }]);
  });

  it('given a profiler that restarted when diffed then the new totals count whole', () => {
    expect(sinceLast(new Map([['a', 50]]), new Map([['a', 2]]), 5)).toEqual([{ name: 'a', selfMs: 2 }]);
  });
});
