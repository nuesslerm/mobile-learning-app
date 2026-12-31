import { Logger } from '@lib/logging';
import { describe, expect, it, vi } from 'vitest';

import { observeRouteChanges } from '../observeRouteChanges';

vi.mock('@lib/logging', () => ({ Logger: { info: vi.fn(), warn: vi.fn() } }));

describe('route logger', () => {
  it('given the navigator is starting, when it becomes ready and changes routes, then it logs each distinct path', () => {
    const listeners = new Set<() => void>();
    let route: { pathname: string; unmatched: boolean } | undefined;
    const onInitialPath = vi.fn();
    const stop = observeRouteChanges(
      () => route,
      (listener) => {
        listeners.add(listener);
        return () => { listeners.delete(listener); };
      },
      onInitialPath,
    );
    function navigate(pathname: string, unmatched = false) {
      route = { pathname, unmatched };
      for (const listener of listeners) listener();
    }

    expect(Logger.info).not.toHaveBeenCalled();
    navigate('/a');
    navigate('/a');
    navigate('/b', true);
    navigate('/b', true);
    stop();
    navigate('/c');

    expect(onInitialPath.mock.calls).toEqual([['/a']]);
    expect(vi.mocked(Logger.warn).mock.calls).toEqual([['nav.unmatched', { pathname: '/b' }]]);
    expect(vi.mocked(Logger.info).mock.calls).toEqual([
      ['route.change', { to: '/a', from: undefined }],
      ['route.change', { to: '/b', from: '/a' }],
    ]);
  });
});
