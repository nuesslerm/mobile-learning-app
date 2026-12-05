import { describe, expect, it } from 'vitest';

import { createPrefetchPolicy } from '../prefetchPolicy';

describe('the prefetch policy', () => {
  it('given a route that was prefetched, when it is asked for again, then the answer is no', () => {
    const policy = createPrefetchPolicy({ maxEditors: 2 });
    expect(policy.take('description', 'two-sum')).toBe(true);
    expect(policy.take('description', 'two-sum')).toBe(false);
  });

  it('given a description and an editor of the same problem, when both are asked for, then each is prefetched once', () => {
    const policy = createPrefetchPolicy({ maxEditors: 2 });
    expect(policy.take('description', 'two-sum')).toBe(true);
    expect(policy.take('editor', 'two-sum')).toBe(true);
  });

  it('given two editors waiting, when a third is asked for, then it is not prefetched', () => {
    const policy = createPrefetchPolicy({ maxEditors: 2 });
    policy.take('editor', 'a');
    policy.take('editor', 'b');
    expect(policy.take('editor', 'c')).toBe(false);
    expect(policy.editorsWaiting()).toBe(2);
  });

  it('given a waiting editor that is opened, when another is asked for, then the freed slot is used', () => {
    const policy = createPrefetchPolicy({ maxEditors: 1 });
    policy.take('editor', 'a');
    expect(policy.take('editor', 'b')).toBe(false);
    policy.opened('editor', 'a');
    expect(policy.take('editor', 'b')).toBe(true);
  });

  it('given a route that was opened, when it is asked for later, then it may be prefetched again', () => {
    const policy = createPrefetchPolicy({ maxEditors: 2 });
    policy.take('description', 'two-sum');
    policy.opened('description', 'two-sum');
    expect(policy.take('description', 'two-sum')).toBe(true);
  });

  it('given descriptions without limit, when many are asked for, then none is refused', () => {
    const policy = createPrefetchPolicy({ maxEditors: 0 });
    expect(['a', 'b', 'c', 'd'].map((id) => policy.take('description', id))).toEqual([true, true, true, true]);
  });
});
