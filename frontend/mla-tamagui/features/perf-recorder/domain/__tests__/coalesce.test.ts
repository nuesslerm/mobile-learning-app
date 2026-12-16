import { describe, expect, it } from 'vitest';
import { coalesceCommits } from '../coalesce';

describe('coalesceCommits', () => {
  it('given three commits within 100 ms when coalesced then one event sums their renders and ms', () => {
    const events = coalesceCommits([{ t: 1000, renders: 4, ms: 2 }, { t: 1030, renders: 6, ms: 3 }, { t: 1080, renders: 1, ms: 0.5 }]);
    expect(events).toEqual([{ t: 1000, durationMs: 80, name: 'react.commit ×3 · 11 renders · 5.5 ms', error: false }]);
  });

  it('given commits 300 ms apart when coalesced then each is its own event', () => {
    expect(coalesceCommits([{ t: 1000, renders: 1, ms: 1 }, { t: 1300, renders: 1, ms: 1 }])).toHaveLength(2);
  });

  it('given no commits when coalesced then there are no events', () => {
    expect(coalesceCommits([])).toEqual([]);
  });
});
