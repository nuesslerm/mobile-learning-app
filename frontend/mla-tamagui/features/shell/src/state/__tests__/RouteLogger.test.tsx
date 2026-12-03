import { Logger } from '@lib/logging';
import { describe, expect, it, vi } from 'vitest';

import { observeRouteChanges } from '../RouteLogger';

vi.mock('@lib/logging', () => ({ Logger: { info: vi.fn() } }));

describe('route logger', () => {
  it('given the navigator is starting, when it becomes ready and changes routes, then it logs each distinct path', () => {
    const listeners = new Set<() => void>();
    let path: string | undefined;
    const stop = observeRouteChanges(
      () => path,
      (listener) => {
        listeners.add(listener);
        return () => { listeners.delete(listener); };
      },
    );
    function navigate(next: string) {
      path = next;
      for (const listener of listeners) listener();
    }

    expect(Logger.info).not.toHaveBeenCalled();
    navigate('/a');
    navigate('/a');
    navigate('/b');
    stop();
    navigate('/c');

    expect(vi.mocked(Logger.info).mock.calls).toEqual([
      ['route.change', { to: '/a', from: undefined }],
      ['route.change', { to: '/b', from: '/a' }],
    ]);
  });
});
