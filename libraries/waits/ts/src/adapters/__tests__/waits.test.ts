import { describe, expect, it } from 'vitest';

import { Exhausted, Missed, pace, retry, waitUntil, withinDeadline } from '../../index';

const POLICY = { firstMs: 1, longestMs: 4, attempts: 3 };

describe('waits', () => {
  it('Given a probe that sees the event on its third look, when waited for, then it resolves with what the probe saw', async () => {
    let looks = 0;
    const found = await waitUntil('the third look', { deadlineMs: 5000 }, () => (++looks === 3 ? looks : undefined));
    expect(found).toBe(3);
  });

  it('Given a probe that never sees the event, when waited for, then it rejects naming what never happened and the deadline', async () => {
    const missed = await waitUntil('the port to open', { deadlineMs: 20 }, () => undefined).catch((error: unknown) => error);
    expect(missed).toBeInstanceOf(Missed);
    expect((missed as Missed).message).toBe('the port to open did not happen within 20 ms');
  });

  it('Given an operation that fails once and one that always fails, when retried, then the first resolves and the second names its attempts', async () => {
    let calls = 0;
    const once = await retry('flaky', POLICY, async () => {
      if (++calls < 2) throw new Error('not yet');
      return calls;
    });
    const never = await retry('broken', POLICY, () => Promise.reject(new Error('down'))).catch((error: unknown) => error);
    expect(once).toBe(2);
    expect(never).toBeInstanceOf(Exhausted);
    expect((never as Exhausted).message).toBe('broken failed 3 times, last: down');
  });

  it('Given a pacing of a held touch, when it runs, then at least its duration has passed', async () => {
    const started = Date.now();
    await pace('a touch is held', 30);
    expect(Date.now() - started).toBeGreaterThanOrEqual(29);
  });

  it('Given a promise that settles in time and one that never does, when raced with a deadline, then the first resolves and the second rejects naming what never happened', async () => {
    const settled = await withinDeadline('the sends to settle', 1000, Promise.resolve('done'));
    const missed = await withinDeadline('the sends to settle', 20, new Promise<string>(() => undefined)).catch((error: unknown) => error);
    expect(settled).toBe('done');
    expect(missed).toBeInstanceOf(Missed);
    expect((missed as Missed).message).toBe('the sends to settle did not happen within 20 ms');
  });
});
