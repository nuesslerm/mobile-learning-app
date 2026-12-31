import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { repeat } from '../repeat';

/** The interval under test, on fake timers. */
const INTERVAL_MS = 1000;

describe('repeat', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it('given work that fails once when three intervals pass then every turn ran', async () => {
    // Given work whose first turn fails
    let turns = 0;
    const stop = repeat(async () => {
      turns += 1;
      if (turns === 1) throw new Error('down');
    }, INTERVAL_MS);

    // When three intervals pass
    await vi.advanceTimersByTimeAsync(3 * INTERVAL_MS);
    stop();

    // Then the failure stopped none of them
    expect(turns).toBe(3);
  });

  it('given a turn that has not finished when its next interval passes then no second one starts beside it', async () => {
    // Given work that waits to be released
    let turns = 0;
    let release = () => undefined as void;
    const stop = repeat(() => {
      turns += 1;
      return new Promise<void>((resolve) => (release = resolve));
    }, INTERVAL_MS);

    // When three intervals pass while the first turn runs, then it finishes and one more passes
    await vi.advanceTimersByTimeAsync(3 * INTERVAL_MS);
    const during = turns;
    release();
    await vi.advanceTimersByTimeAsync(INTERVAL_MS);
    stop();

    // Then the second turn started only after the first
    expect([during, turns]).toEqual([1, 2]);
  });

  it('given running work when it is stopped then no further turn runs', async () => {
    // Given work that ran once
    let turns = 0;
    const stop = repeat(async () => void (turns += 1), INTERVAL_MS);
    await vi.advanceTimersByTimeAsync(INTERVAL_MS);

    // When it is stopped and time passes
    stop();
    await vi.advanceTimersByTimeAsync(3 * INTERVAL_MS);

    // Then it ran no more
    expect(turns).toBe(1);
  });
});
