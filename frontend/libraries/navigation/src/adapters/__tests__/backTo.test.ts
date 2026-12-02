import { beforeEach, describe, expect, it, vi } from 'vitest';

const router = vi.hoisted(() => ({ canGoBack: vi.fn(), back: vi.fn(), replace: vi.fn() }));
vi.mock('expo-router', () => ({ router }));

import { backTo } from '../backTo';

describe('backTo', () => {
  beforeEach(() => vi.clearAllMocks());

  it('given a history entry, when backing out, then the router goes back and does not replace', () => {
    router.canGoBack.mockReturnValue(true);

    backTo('/settings' as never);

    expect([router.back.mock.calls.length, router.replace.mock.calls.length]).toEqual([1, 0]);
  });

  it('given a cold start with no history, when backing out, then the fallback replaces the page', () => {
    router.canGoBack.mockReturnValue(false);

    backTo('/settings' as never);

    expect(router.back).not.toHaveBeenCalled();
    expect(router.replace).toHaveBeenCalledWith('/settings');
  });
});
