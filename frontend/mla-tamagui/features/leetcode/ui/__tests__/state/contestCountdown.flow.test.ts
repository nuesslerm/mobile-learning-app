import { act, renderHook } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { useContestCountdown } from '../../../state/contestCountdown';

describe('contest countdown', () => {
  afterEach(() => vi.useRealTimers());

  it('given a contest starts in two seconds, when time advances through its start, then the countdown stops at zero', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    const startsAt = Date.now() + 2000;
    const { result } = renderHook(() => useContestCountdown(startsAt));

    expect(result.current).toBe(2);

    await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
    expect(result.current).toBe(1);

    await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
    expect(result.current).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });
});
