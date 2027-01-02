// @vitest-environment jsdom
import { renderHook } from '@lib/flow-test-harness';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { useNavigationTouchStore } from '../navigationTouchStore';

describe('navigation touch protection', () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ['performance', 'setTimeout', 'clearTimeout'] }));
  afterEach(() => vi.useRealTimers());

  it('given a library touch, when the same tap burst reaches a sheet, then protection follows the last tap until it expires', () => {
    const store = renderHook(() => useNavigationTouchStore()).result.current;
    const sheet = '/leetcode/two-sum/description';

    expect(store.capture('/', 40, 50)).toBe(false);
    expect(store.getSnapshot()).toMatchObject({ path: '/', x: 40, y: 50 });

    vi.advanceTimersByTime(900);
    expect(store.capture(sheet, 45, 50)).toBe(true);
    vi.advanceTimersByTime(400);
    expect(store.getSnapshot()).toMatchObject({ x: 40, y: 50 });

    store.extend();
    vi.advanceTimersByTime(499);
    expect(store.getSnapshot()).not.toBeNull();
    vi.advanceTimersByTime(1);
    expect(store.getSnapshot()).toBeNull();
    expect(store.capture(sheet, 45, 50)).toBe(false);
  });

  it('given a library touch, when a distant tap reaches another page, then the old touch no longer blocks anything', () => {
    const store = renderHook(() => useNavigationTouchStore()).result.current;
    store.capture('/', 40, 50);

    expect(store.capture('/settings', 100, 50)).toBe(false);
    expect(store.getSnapshot()).toBeNull();
  });
});
